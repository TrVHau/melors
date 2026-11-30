use super::*;

impl App {
    pub fn toggle_shuffle(&mut self) -> Result<bool> {
        self.clear_active_playlist_context();
        self.session.playback_state.shuffle_enabled = !self.session.playback_state.shuffle_enabled;
        self.rebuild_queue()?;
        self.persist_playback_state()?;
        Ok(self.session.playback_state.shuffle_enabled)
    }

    pub fn queue_ids(&self) -> &[i64] {
        &self.session.queue
    }

    pub fn active_playlist_id(&self) -> Option<i64> {
        self.session.active_playlist_id
    }

    pub fn active_playlist_name(&self) -> Option<&str> {
        self.session.active_playlist_name.as_deref()
    }

    pub fn enqueue_track(&mut self, track_id: i64) -> Result<bool> {
        if self.track_by_id(track_id).is_none() || self.session.queue.contains(&track_id) {
            return Ok(false);
        }

        self.clear_active_playlist_context();
        self.session.queue.push(track_id);
        self.persist_queue()?;
        Ok(true)
    }

    pub fn enqueue_tracks_batch(&mut self, track_ids: &[i64]) -> Result<usize> {
        let mut seen: HashSet<i64> = self.session.queue.iter().copied().collect();
        let mut added = 0usize;
        for &track_id in track_ids {
            if self.track_by_id(track_id).is_some() && seen.insert(track_id) {
                self.session.queue.push(track_id);
                added += 1;
            }
        }
        if added > 0 {
            self.clear_active_playlist_context();
            self.persist_queue()?;
        }
        Ok(added)
    }

    pub fn enqueue_next_track(&mut self, track_id: i64) -> Result<bool> {
        if self.track_by_id(track_id).is_none() {
            return Ok(false);
        }

        let current_id = self.session.playback_state.current_track_id;
        if !insert_next_in_queue(&mut self.session.queue, track_id, current_id) {
            return Ok(false);
        }

        self.clear_active_playlist_context();
        self.persist_queue()?;
        Ok(true)
    }

    pub fn remove_from_queue_at(&mut self, index: usize) -> Result<Option<i64>> {
        if index >= self.session.queue.len() {
            return Ok(None);
        }

        let removed_id = self.session.queue.remove(index);
        self.clear_active_playlist_context();
        self.persist_queue()?;

        if self.session.playback_state.current_track_id == Some(removed_id) {
            self.player.stop();
            self.session.playback_state.current_track_id = None;
            self.session.playback_state.position_secs = 0;
            self.persist_playback_state()?;
        }

        Ok(Some(removed_id))
    }

    pub fn move_queue_item(&mut self, from_idx: usize, to_idx: usize) -> Result<bool> {
        if !swap_queue_items(&mut self.session.queue, from_idx, to_idx) {
            return Ok(false);
        }

        self.clear_active_playlist_context();
        self.persist_queue()?;
        Ok(true)
    }

    pub fn clear_queue(&mut self) -> Result<()> {
        self.clear_active_playlist_context();
        if let Some(current_id) = self.session.playback_state.current_track_id
            && self.player.has_active_sink()
        {
            self.session.queue = vec![current_id];
        } else {
            self.session.queue.clear();
        }
        self.persist_queue()?;
        Ok(())
    }

    pub fn play_track_in_context(
        &mut self,
        track_id: i64,
        context_ids: &[i64],
        playlist_ctx: Option<(i64, String)>,
    ) -> Result<()> {
        let mut ids: Vec<i64> = context_ids
            .iter()
            .copied()
            .filter(|id| self.track_by_id(*id).is_some())
            .collect();

        if !ids.contains(&track_id) && self.track_by_id(track_id).is_some() {
            ids.insert(0, track_id);
        }

        if self.session.playback_state.shuffle_enabled {
            shuffle_vec(&mut ids, Some(track_id));
        }

        self.session.queue = ids;
        if let Some((playlist_id, playlist_name)) = playlist_ctx {
            self.session.active_playlist_id = Some(playlist_id);
            self.session.active_playlist_name = Some(playlist_name);
            self.session.playback_state.last_playlist_id = Some(playlist_id);
        } else {
            self.clear_active_playlist_context();
        }
        self.persist_queue()?;
        self.play_track(track_id)
    }

    pub(super) fn rebuild_queue(&mut self) -> Result<()> {
        self.clear_active_playlist_context();
        let mut ids: Vec<i64> = self.session.tracks.iter().map(|t| t.id).collect();
        if self.session.playback_state.shuffle_enabled {
            shuffle_vec(&mut ids, self.session.playback_state.current_track_id);
        }
        self.session.queue = ids;
        self.persist_queue()?;
        Ok(())
    }

    pub(super) fn normalize_queue(&mut self) -> Result<()> {
        let valid_ids: HashSet<i64> = self.session.tracks.iter().map(|track| track.id).collect();
        let original_len = self.session.queue.len();
        self.session.queue.retain(|id| valid_ids.contains(id));

        if self.session.queue.is_empty() && !self.session.tracks.is_empty() {
            self.rebuild_queue()?;
            return Ok(());
        }

        if self.session.queue.len() != original_len {
            self.persist_queue()?;
        }

        Ok(())
    }

    pub(super) fn ensure_track_in_queue(&mut self, track_id: i64) -> Result<()> {
        if self.session.queue.contains(&track_id) {
            return Ok(());
        }

        self.clear_active_playlist_context();
        self.session.queue.push(track_id);
        self.persist_queue()?;
        Ok(())
    }

    pub(super) fn activate_playlist_queue(
        &mut self,
        playlist_id: i64,
        playlist_name: String,
    ) -> Result<Vec<i64>> {
        let track_ids: Vec<i64> = self
            .playlist_items(playlist_id)
            .iter()
            .filter(|item| !item.is_missing)
            .filter_map(|item| item.track_id)
            .filter(|track_id| self.track_by_id(*track_id).is_some())
            .collect();

        self.session.queue = track_ids.clone();
        self.session.active_playlist_id = Some(playlist_id);
        self.session.active_playlist_name = Some(playlist_name);
        self.persist_queue()?;
        Ok(track_ids)
    }

    pub(super) fn sync_active_playlist_queue_if_needed(&mut self, playlist_id: i64) -> Result<()> {
        if self.session.active_playlist_id != Some(playlist_id) {
            return Ok(());
        }

        let playlist_name = self
            .session
            .active_playlist_name
            .clone()
            .unwrap_or_else(|| format!("Playlist {}", playlist_id));
        let current_track_id = self.session.playback_state.current_track_id;
        let track_ids = self.activate_playlist_queue(playlist_id, playlist_name)?;

        if track_ids.is_empty() {
            self.session.playback_state.current_track_id = None;
            self.session.playback_state.position_secs = 0;
            self.persist_playback_state()?;
        } else if let Some(current_track_id) = current_track_id
            && !track_ids.contains(&current_track_id)
        {
            self.play_track(track_ids[0])?;
        }

        Ok(())
    }

    pub(super) fn persist_queue(&mut self) -> Result<()> {
        self.storage.replace_queue(&self.session.queue)?;
        self.session.queue_version = self.session.queue_version.saturating_add(1);
        Ok(())
    }

    pub(super) fn clear_active_playlist_context(&mut self) {
        self.session.active_playlist_id = None;
        self.session.active_playlist_name = None;
    }
}

fn insert_next_in_queue(queue: &mut Vec<i64>, track_id: i64, current_id: Option<i64>) -> bool {
    if current_id == Some(track_id) {
        return false;
    }

    queue.retain(|&id| id != track_id);
    let insert_idx = current_id
        .and_then(|curr| queue.iter().position(|&id| id == curr))
        .map(|idx| idx + 1)
        .unwrap_or(0)
        .min(queue.len());
    queue.insert(insert_idx, track_id);
    true
}

fn swap_queue_items(queue: &mut [i64], from_idx: usize, to_idx: usize) -> bool {
    if from_idx >= queue.len() || to_idx >= queue.len() || from_idx == to_idx {
        return false;
    }
    queue.swap(from_idx, to_idx);
    true
}

#[cfg(test)]
mod tests {
    use super::{insert_next_in_queue, swap_queue_items};

    #[test]
    fn insert_next_places_track_after_current_and_deduplicates() {
        let mut queue = vec![10, 20, 30, 40];
        assert!(insert_next_in_queue(&mut queue, 40, Some(10)));
        assert_eq!(queue, vec![10, 40, 20, 30]);

        assert!(!insert_next_in_queue(&mut queue, 10, Some(10)));
        assert_eq!(queue, vec![10, 40, 20, 30]);
    }

    #[test]
    fn insert_next_places_track_at_front_when_no_current() {
        let mut queue = vec![10, 20];
        assert!(insert_next_in_queue(&mut queue, 30, None));
        assert_eq!(queue, vec![30, 10, 20]);
    }

    #[test]
    fn swap_queue_items_validates_bounds() {
        let mut queue = vec![1, 2, 3];
        assert!(swap_queue_items(&mut queue, 0, 2));
        assert_eq!(queue, vec![3, 2, 1]);
        assert!(!swap_queue_items(&mut queue, 0, 5));
        assert!(!swap_queue_items(&mut queue, 1, 1));
    }
}
