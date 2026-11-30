use super::*;

impl App {
    pub fn persist_playback_state(&mut self) -> Result<()> {
        self.playback_state_dirty = true;
        self.flush_playback_state(false)
    }

    pub fn persist_playback_state_now(&mut self) -> Result<()> {
        self.playback_state_dirty = true;
        self.flush_playback_state(true)
    }

    pub fn play_track(&mut self, track_id: i64) -> Result<()> {
        self.ensure_track_in_queue(track_id)?;
        self.play_track_from_position(track_id, 0, true)?;
        Ok(())
    }

    pub fn next_track(&mut self) -> Result<()> {
        let current_idx = self.current_queue_index().unwrap_or(usize::MAX);

        let Some(next_idx) = compute_next_track_index(
            self.session.queue.len(),
            current_idx,
            self.session.playback_state.repeat_mode,
        ) else {
            return Ok(());
        };

        let id = self.session.queue[next_idx];
        self.play_track(id)
    }

    pub fn prev_track(&mut self) -> Result<()> {
        if self.player.has_active_sink()
            && should_restart_instead_of_prev(self.player.current_position_secs())
        {
            self.player.seek_to(0)?;
            self.session.playback_state.position_secs = 0;
            self.persist_playback_state()?;
            return Ok(());
        }

        let current_idx = self.current_queue_index().unwrap_or(0);

        let Some(prev_idx) = compute_prev_track_index(self.session.queue.len(), current_idx) else {
            return Ok(());
        };

        let id = self.session.queue[prev_idx];
        self.play_track(id)
    }

    pub fn seek(&mut self, delta_secs: i64) -> Result<()> {
        let max_dur = self.current_track().and_then(|track| track.duration_secs);
        let next = if self.player.has_active_sink() {
            let candidate = (self.player.current_position_secs() + delta_secs).max(0);
            let clamped = max_dur.map_or(candidate, |dur| candidate.min(dur.max(0)));
            self.player.seek_to(clamped)?;
            clamped
        } else if self.session.playback_state.current_track_id.is_some() {
            let candidate = (self.session.playback_state.position_secs + delta_secs).max(0);
            max_dur.map_or(candidate, |dur| candidate.min(dur.max(0)))
        } else {
            return Ok(());
        };
        self.session.playback_state.position_secs = next;
        self.persist_playback_state()?;
        Ok(())
    }

    pub fn toggle_play_pause(&mut self) -> Result<bool> {
        if self.player.has_active_sink() {
            let paused = self.player.toggle_pause();
            return Ok(paused);
        }

        if let Some(track_id) = self.session.playback_state.current_track_id {
            let start_at = self.session.playback_state.position_secs;
            self.play_track_from_position(track_id, start_at, false)?;
            return Ok(false);
        }

        if let Some(first_track) = self.session.tracks.first() {
            self.play_track(first_track.id)?;
            return Ok(false);
        }

        Ok(true)
    }

    pub fn refresh_playback_position(&mut self) -> Result<()> {
        for (path, duration_secs) in self.player.poll_analysis_results() {
            self.backfill_track_duration_by_path(&path, duration_secs)?;
        }

        if self.player.consume_track_finished() {
            let previous_track = self.session.playback_state.current_track_id;
            self.next_track()?;

            if self.session.playback_state.current_track_id == previous_track
                && !self.player.has_active_sink()
            {
                self.session.playback_state.current_track_id = None;
                self.session.playback_state.position_secs = 0;
                self.persist_playback_state()?;
            }
        }

        if self.player.has_active_sink() {
            self.session.playback_state.position_secs = self.player.current_position_secs();
        }
        self.flush_playback_state(false)?;
        Ok(())
    }

    pub fn toggle_repeat(&mut self) -> Result<RepeatMode> {
        self.session.playback_state.repeat_mode = self.session.playback_state.repeat_mode.cycle();
        self.persist_playback_state()?;
        Ok(self.session.playback_state.repeat_mode)
    }

    pub fn adjust_volume(&mut self, delta: f32) -> Result<u8> {
        let percent = self.player.adjust_volume(delta);
        self.session.playback_state.volume_percent = percent;
        self.session.playback_state.muted = self.player.is_muted();
        self.persist_playback_state()?;
        Ok(percent)
    }

    pub fn toggle_mute(&mut self) -> Result<bool> {
        let muted = self.player.toggle_mute();
        self.session.playback_state.muted = muted;
        self.persist_playback_state()?;
        Ok(muted)
    }

    pub fn is_muted(&self) -> bool {
        self.player.is_muted()
    }

    pub fn set_theme_name(&mut self, theme: &str) -> Result<()> {
        if self.session.playback_state.theme != theme {
            self.session.playback_state.theme = theme.to_string();
            self.persist_playback_state()?;
        }
        Ok(())
    }

    pub fn set_visualizer_mode_name(&mut self, mode: &str) -> Result<()> {
        if self.session.playback_state.visualizer_mode != mode {
            self.session.playback_state.visualizer_mode = mode.to_string();
            self.persist_playback_state()?;
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn set_active_tab_name(&mut self, tab: &str) -> Result<()> {
        if self.session.playback_state.active_tab != tab {
            self.session.playback_state.active_tab = tab.to_string();
            self.persist_playback_state()?;
        }
        Ok(())
    }

    pub fn volume_percent(&self) -> u8 {
        self.player.volume_percent()
    }

    pub fn is_actively_playing(&self) -> bool {
        self.player.has_active_sink() && !self.player.is_paused()
    }

    pub fn has_analysis(&self) -> bool {
        self.player.has_analysis()
    }

    pub fn visualizer_levels(&self, bars: usize) -> Vec<(f32, f32)> {
        self.player.visualizer_levels(bars)
    }

    pub(super) fn flush_playback_state(&mut self, force: bool) -> Result<()> {
        if !self.playback_state_dirty {
            return Ok(());
        }

        let unchanged = self
            .last_persisted_playback_state
            .as_ref()
            .is_some_and(|last| *last == self.session.playback_state);
        if unchanged {
            self.playback_state_dirty = false;
            return Ok(());
        }

        if !force
            && self
                .last_persisted_at
                .is_some_and(|at| at.elapsed() < PLAYBACK_PERSIST_DEBOUNCE)
        {
            return Ok(());
        }

        self.storage
            .save_playback_state(&self.session.playback_state)?;
        self.last_persisted_playback_state = Some(self.session.playback_state.clone());
        self.last_persisted_at = Some(std::time::Instant::now());
        self.playback_state_dirty = false;
        Ok(())
    }

    fn set_track_duration(&mut self, track_id: i64, duration_secs: i64) -> Result<()> {
        self.storage
            .update_track_duration(track_id, duration_secs)?;
        if let Some(&idx) = self.session.track_index_by_id.get(&track_id)
            && let Some(track) = self.session.tracks.get_mut(idx)
        {
            track.duration_secs = Some(duration_secs);
            self.session.tracks_version = self.session.tracks_version.saturating_add(1);
        }
        Ok(())
    }

    fn backfill_track_duration_by_path(&mut self, path: &Path, duration_secs: i64) -> Result<()> {
        let Some(track_id) = self
            .session
            .tracks
            .iter()
            .find(|track| track.path == path && track.duration_secs.is_none())
            .map(|track| track.id)
        else {
            return Ok(());
        };
        self.set_track_duration(track_id, duration_secs)
    }

    fn current_queue_index(&self) -> Option<usize> {
        self.session.playback_state.current_track_id.and_then(|id| {
            self.session
                .queue
                .iter()
                .position(|queue_id| *queue_id == id)
        })
    }

    fn play_track_from_position(
        &mut self,
        track_id: i64,
        start_at: i64,
        increment_play_count: bool,
    ) -> Result<()> {
        let Some((path, mtime, known_duration)) = self
            .track_by_id(track_id)
            .map(|track| (track.path.clone(), track.mtime, track.duration_secs))
        else {
            return Ok(());
        };

        let probed_duration = self.player.play_file(&path, mtime, start_at)?;
        if known_duration.is_none()
            && let Some(duration_secs) = probed_duration
        {
            self.set_track_duration(track_id, duration_secs)?;
        }
        self.session.playback_state.current_track_id = Some(track_id);
        self.session.playback_state.position_secs = start_at;
        if increment_play_count {
            self.storage.increment_play_count(track_id)?;
        }
        self.persist_playback_state()?;
        Ok(())
    }
}

fn should_restart_instead_of_prev(position_secs: i64) -> bool {
    position_secs > 3
}

fn compute_next_track_index(
    queue_len: usize,
    current_idx: usize,
    repeat_mode: RepeatMode,
) -> Option<usize> {
    if queue_len == 0 {
        return None;
    }
    if current_idx == usize::MAX {
        return Some(0);
    }
    if current_idx + 1 < queue_len {
        return Some(current_idx + 1);
    }
    match repeat_mode {
        RepeatMode::RepeatAll => Some(0),
        RepeatMode::RepeatOne => Some(current_idx),
        RepeatMode::Off => None,
    }
}

fn compute_prev_track_index(queue_len: usize, current_idx: usize) -> Option<usize> {
    if queue_len == 0 {
        return None;
    }
    if current_idx == 0 {
        Some(0)
    } else {
        Some(current_idx - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compute_next_track_index, compute_prev_track_index, should_restart_instead_of_prev,
    };
    use crate::core::model::RepeatMode;

    #[test]
    fn next_track_index_respects_repeat_modes() {
        assert_eq!(
            compute_next_track_index(3, 2, RepeatMode::Off),
            None,
            "no wrap when repeat is off"
        );
        assert_eq!(
            compute_next_track_index(3, 2, RepeatMode::RepeatAll),
            Some(0),
            "wrap when repeat all"
        );
        assert_eq!(
            compute_next_track_index(3, 2, RepeatMode::RepeatOne),
            Some(2),
            "stay on same when repeat one"
        );
    }

    #[test]
    fn prev_track_index_clamps_to_zero() {
        assert_eq!(compute_prev_track_index(3, 0), Some(0));
        assert_eq!(compute_prev_track_index(3, 2), Some(1));
        assert_eq!(compute_prev_track_index(0, 0), None);
    }

    #[test]
    fn prev_track_restarts_when_elapsed_exceeds_three_seconds() {
        assert!(!should_restart_instead_of_prev(0));
        assert!(!should_restart_instead_of_prev(3));
        assert!(should_restart_instead_of_prev(4));
    }
}
