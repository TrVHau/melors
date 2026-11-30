use super::*;

impl UiState {
    fn is_filtering_library(&self) -> bool {
        self.mode == InputMode::Search
    }

    pub fn visible_track_ids(&mut self, app: &App) -> Vec<i64> {
        match self.active_tab {
            ActiveTab::Queue => app.queue_ids().to_vec(),
            ActiveTab::Playlists => {
                if let Some(playlist_id) = self.selected_playlist_id(app) {
                    app.playlist_items(playlist_id)
                        .iter()
                        .filter(|item| !item.is_missing)
                        .filter_map(|item| item.track_id)
                        .collect()
                } else {
                    Vec::new()
                }
            }
            ActiveTab::Library | ActiveTab::Favorites => {
                self.refresh_library_cache(app);
                self.library_cached_track_ids.clone()
            }
        }
    }

    pub fn selected_track_id(&mut self, app: &App) -> Option<i64> {
        match self.active_tab {
            ActiveTab::Queue => {
                let queue = app.queue_ids();
                if queue.is_empty() {
                    return None;
                }
                queue
                    .get(min(self.queue_selected, queue.len() - 1))
                    .copied()
            }
            ActiveTab::Playlists => {
                if self.playlist_modal_mode != PlaylistModalMode::BrowseItems {
                    return None;
                }
                let playlist_id = self.selected_playlist_id(app)?;
                let items = app.playlist_items(playlist_id);
                if items.is_empty() {
                    return None;
                }
                let idx = min(self.playlist_item_selected, items.len() - 1);
                items[idx].track_id.filter(|_| !items[idx].is_missing)
            }
            ActiveTab::Library | ActiveTab::Favorites => {
                self.refresh_library_cache(app);
                if self.library_cached_track_ids.is_empty() {
                    return None;
                }
                let selected = self.active_track_selection();
                self.library_cached_track_ids
                    .get(min(selected, self.library_cached_track_ids.len() - 1))
                    .copied()
            }
        }
    }

    pub(crate) fn viewport_range_with_scroll(
        selected: usize,
        scroll_offset: &mut usize,
        rows_len: usize,
        viewport_height: usize,
    ) -> (usize, usize) {
        if rows_len == 0 || viewport_height == 0 {
            *scroll_offset = 0;
            return (0, 0);
        }

        let clamped_selected = selected.min(rows_len - 1);
        let max_offset = rows_len.saturating_sub(viewport_height);
        let mut offset = (*scroll_offset).min(max_offset);

        if clamped_selected < offset {
            offset = clamped_selected;
        } else if clamped_selected >= offset + viewport_height {
            offset = clamped_selected + 1 - viewport_height;
        }

        *scroll_offset = offset;
        let end = (offset + viewport_height).min(rows_len);
        (offset, end)
    }

    pub(crate) fn refresh_library_cache(&mut self, app: &App) {
        let tracks_version = app.tracks_version();
        if self.library_cache_tracks_version == tracks_version
            && self.library_cache_query == self.search_input
            && self.library_cache_mode == self.mode
            && self.library_cache_tab == self.active_tab
            && self.library_cache_sort_mode == self.sort_mode
        {
            return;
        }

        self.library_cached_track_ids.clear();
        let mut keep_search_relevance_order = false;

        if self.is_filtering_library() {
            self.search_warning = Self::search_warning_for_query(&self.search_input);
            keep_search_relevance_order = App::parse_search_orchestration_query(&self.search_input)
                .residual_term
                .is_some();
            let ids = app
                .search_track_ids_action(&self.search_input)
                .unwrap_or_default();
            if self.active_tab == ActiveTab::Favorites {
                for id in ids {
                    if app.track_by_id(id).is_some_and(|track| track.favorite) {
                        self.library_cached_track_ids.push(id);
                    }
                }
            } else {
                self.library_cached_track_ids = ids;
            }
        } else {
            self.search_warning = None;
            let tracks = app.tracks();
            self.library_cached_track_ids.reserve(tracks.len());
            for track in tracks {
                if self.active_tab == ActiveTab::Favorites && !track.favorite {
                    continue;
                }
                self.library_cached_track_ids.push(track.id);
            }
        }

        if !keep_search_relevance_order && self.sort_mode != SortMode::Artist {
            sort_track_ids(app, &mut self.library_cached_track_ids, self.sort_mode);
        }

        self.library_cache_tracks_version = tracks_version;
        self.library_cache_query = self.search_input.clone();
        self.library_cache_mode = self.mode;
        self.library_cache_tab = self.active_tab;
        self.library_cache_sort_mode = self.sort_mode;
    }

    pub(crate) fn refresh_lyrics_for_track(
        &mut self,
        track: Option<&crate::core::model::Track>,
    ) -> Option<&crate::features::lyrics::ParsedLyrics> {
        let Some(track) = track else {
            self.lyrics_cached_track_id = None;
            self.lyrics_cached = None;
            return None;
        };
        if self.lyrics_cached_track_id != Some(track.id) || self.lyrics_cached_mtime != track.mtime
        {
            self.lyrics_cached_track_id = Some(track.id);
            self.lyrics_cached_mtime = track.mtime;
            self.lyrics_cached = crate::features::lyrics::load_lrc_for_audio(&track.path);
        }
        self.lyrics_cached.as_ref()
    }

    pub(super) fn invalidate_library_cache(&mut self) {
        self.library_cache_tracks_version = 0;
        self.library_cache_query.clear();
        self.library_scroll_offset = 0;
        self.favorites_scroll_offset = 0;
        self.library_cached_track_ids.clear();
    }

    pub fn cached_track_seed(&mut self, app: &App) -> u64 {
        let current_track_id = app.playback_state().current_track_id;
        let tracks_version = app.tracks_version();
        if self.seed_cache_valid
            && self.seed_cached_track_id == current_track_id
            && self.seed_cached_tracks_version == tracks_version
        {
            return self.seed_cached_value;
        }
        let mut hasher = DefaultHasher::new();
        if let Some(track) = app.current_track() {
            track.id.hash(&mut hasher);
            track.path.hash(&mut hasher);
            track.title.hash(&mut hasher);
            track.artist.hash(&mut hasher);
            track.album.hash(&mut hasher);
            track.duration_secs.hash(&mut hasher);
        } else {
            0u64.hash(&mut hasher);
        }
        let value = hasher.finish();
        self.seed_cache_valid = true;
        self.seed_cached_track_id = current_track_id;
        self.seed_cached_tracks_version = tracks_version;
        self.seed_cached_value = value;
        value
    }
}

fn sort_track_ids(app: &App, ids: &mut [i64], sort_mode: SortMode) {
    ids.sort_by(|a, b| {
        let ta = app.track_by_id(*a);
        let tb = app.track_by_id(*b);
        match (ta, tb) {
            (Some(ta), Some(tb)) => match sort_mode {
                SortMode::Artist => a.cmp(b),
                SortMode::Title => ta
                    .title
                    .to_lowercase()
                    .cmp(&tb.title.to_lowercase())
                    .then_with(|| a.cmp(b)),
                SortMode::Plays => tb
                    .play_count
                    .cmp(&ta.play_count)
                    .then_with(|| ta.title.to_lowercase().cmp(&tb.title.to_lowercase()))
                    .then_with(|| a.cmp(b)),
                SortMode::Recent => tb
                    .mtime
                    .cmp(&ta.mtime)
                    .then_with(|| ta.title.to_lowercase().cmp(&tb.title.to_lowercase()))
                    .then_with(|| a.cmp(b)),
            },
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.cmp(b),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_range_tracks_selection_window() {
        let mut offset = 0;
        assert_eq!(
            UiState::viewport_range_with_scroll(0, &mut offset, 0, 10),
            (0, 0)
        );
        assert_eq!(
            UiState::viewport_range_with_scroll(0, &mut offset, 50, 0),
            (0, 0)
        );

        assert_eq!(
            UiState::viewport_range_with_scroll(15, &mut offset, 50, 10),
            (6, 16)
        );
        assert_eq!(
            UiState::viewport_range_with_scroll(10, &mut offset, 50, 10),
            (6, 16)
        );
        assert_eq!(
            UiState::viewport_range_with_scroll(3, &mut offset, 50, 10),
            (3, 13)
        );
    }
}
