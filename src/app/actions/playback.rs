use std::time::Instant;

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

    pub fn play_or_resume(&mut self) -> Result<()> {
        if self.player.has_active_sink() {
            let _ = self.player.resume_if_paused();
            return Ok(());
        }
        let _ = self.toggle_play_pause()?;
        Ok(())
    }

    pub fn pause_playback(&mut self) -> Result<()> {
        if self.player.pause_if_playing() {
            self.session.playback_state.position_secs = self.player.current_position_secs();
            self.persist_playback_state()?;
        }
        Ok(())
    }

    pub fn stop_playback(&mut self) -> Result<()> {
        self.player.stop();
        self.session.playback_state.position_secs = 0;
        self.persist_playback_state()?;
        Ok(())
    }

    pub fn seek_to_position(&mut self, target_secs: i64) -> Result<()> {
        let max_dur = self.current_track().and_then(|track| track.duration_secs);
        let candidate = target_secs.max(0);
        let clamped = max_dur.map_or(candidate, |dur| candidate.min(dur.max(0)));
        if self.player.has_active_sink() {
            self.player.seek_to(clamped)?;
            self.session.playback_state.position_secs = clamped;
            self.persist_playback_state()?;
        } else if self.session.playback_state.current_track_id.is_some() {
            self.session.playback_state.position_secs = clamped;
            self.persist_playback_state()?;
        }
        Ok(())
    }

    pub fn refresh_playback_position(&mut self) -> Result<Option<String>> {
        for (path, duration_secs) in self.player.poll_analysis_results() {
            self.backfill_track_duration_by_path(&path, duration_secs)?;
        }

        let mut status_notice = None;
        if let Some(deadline) = self.sleep_deadline
            && Instant::now() >= deadline
        {
            self.sleep_deadline = None;
            self.sleep_duration_mins = 0;
            if self.player.pause_if_playing() {
                self.session.playback_state.position_secs = self.player.current_position_secs();
                self.persist_playback_state_now()?;
            }
            status_notice = Some(String::from("Sleep timer ended — paused"));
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
        Ok(status_notice)
    }

    pub fn cycle_sleep_timer(&mut self) -> Option<u64> {
        let next_mins = match self.sleep_duration_mins {
            0 => 15,
            15 => 30,
            30 => 45,
            45 => 60,
            _ => 0,
        };
        self.sleep_duration_mins = next_mins;
        self.sleep_deadline = if next_mins == 0 {
            None
        } else {
            Some(Instant::now() + Duration::from_secs(next_mins * 60))
        };
        (next_mins > 0).then_some(next_mins)
    }

    pub fn sleep_remaining_secs(&self) -> Option<i64> {
        let deadline = self.sleep_deadline?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        Some(remaining.as_secs().max(1) as i64)
    }

    pub fn playback_position_f32(&self) -> f32 {
        if self.player.has_active_sink() {
            self.player.current_position_f32()
        } else {
            self.session.playback_state.position_secs.max(0) as f32
        }
    }

    pub fn set_repeat_mode(&mut self, mode: RepeatMode) -> Result<()> {
        if self.session.playback_state.repeat_mode != mode {
            self.session.playback_state.repeat_mode = mode;
            self.persist_playback_state()?;
        }
        Ok(())
    }

    pub fn set_volume_percent(&mut self, percent: u8) -> Result<()> {
        let clamped = percent.min(150);
        let delta = (f32::from(clamped) / 100.0) - (f32::from(self.volume_percent()) / 100.0);
        let _ = self.adjust_volume(delta)?;
        Ok(())
    }

    pub fn mpris_snapshot(&self) -> crate::services::mpris::MprisSnapshot {
        let queue_len = self.session.queue.len();
        let current_idx = self.current_queue_index();
        let can_go_next = queue_len > 0
            && (self.session.playback_state.repeat_mode != RepeatMode::Off
                || current_idx.is_none_or(|idx| idx + 1 < queue_len));
        let can_go_previous = queue_len > 0;
        let track = self.current_track();
        crate::services::mpris::MprisSnapshot {
            track_id: track.map(|t| t.id),
            title: track
                .map(|t| t.title.clone())
                .unwrap_or_else(|| String::from("melors")),
            artist: track.and_then(|t| t.artist.clone()),
            album: track.and_then(|t| t.album.clone()),
            url: track.map(|t| format!("file://{}", t.path.to_string_lossy())),
            duration_secs: track.and_then(|t| t.duration_secs),
            position_secs: self.session.playback_state.position_secs.max(0),
            is_playing: self.is_actively_playing(),
            has_track: track.is_some(),
            repeat_mode: self.session.playback_state.repeat_mode,
            shuffle_enabled: self.session.playback_state.shuffle_enabled,
            volume_percent: self.volume_percent(),
            muted: self.is_muted(),
            can_go_next,
            can_go_previous,
        }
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

    fn update_playback_pref(
        &mut self,
        accessor: fn(&mut crate::core::model::PlaybackState) -> &mut String,
        value: &str,
    ) -> Result<()> {
        if accessor(&mut self.session.playback_state) != value {
            *accessor(&mut self.session.playback_state) = value.to_string();
            self.persist_playback_state()?;
        }
        Ok(())
    }

    pub fn set_theme_name(&mut self, theme: &str) -> Result<()> {
        self.update_playback_pref(|state| &mut state.theme, theme)
    }

    pub fn set_visualizer_mode_name(&mut self, mode: &str) -> Result<()> {
        self.update_playback_pref(|state| &mut state.visualizer_mode, mode)
    }

    pub fn set_sort_mode_name(&mut self, sort_mode: &str) -> Result<()> {
        self.update_playback_pref(|state| &mut state.sort_mode, sort_mode)
    }

    pub fn set_active_tab_name(&mut self, tab: &str) -> Result<()> {
        self.update_playback_pref(|state| &mut state.active_tab, tab)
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
