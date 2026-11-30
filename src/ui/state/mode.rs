use super::*;

impl UiState {
    pub fn set_visualizer_mode(&mut self, mode: VisualizerMode) {
        self.visualizer_mode = mode;
    }

    pub fn cycle_theme(&mut self) -> UiTheme {
        self.theme = self.theme.cycle();
        self.theme
    }

    pub fn switch_tab(&mut self, app: &mut App, tab: ActiveTab) {
        if self.active_tab == tab {
            return;
        }
        self.active_tab = tab;
        self.playlist_add_track_id = None;
        if tab != ActiveTab::Playlists {
            self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
        }
        self.invalidate_library_cache();
        let _ = app.set_active_tab_name(&tab.to_string());
    }

    pub fn enter_search_mode(&mut self) {
        if !matches!(self.active_tab, ActiveTab::Library | ActiveTab::Favorites) {
            self.active_tab = ActiveTab::Library;
        }
        self.mode = InputMode::Search;
        self.search_input.clear();
        self.search_cursor = 0;
        self.search_warning = None;
        self.set_active_track_selection(0);
        self.invalidate_library_cache();
    }

    pub fn exit_search_mode(&mut self) {
        self.mode = InputMode::Normal;
        self.search_input.clear();
        self.search_cursor = 0;
        self.search_warning = None;
        self.set_active_track_selection(0);
        self.invalidate_library_cache();
    }

    pub fn enter_edit_tag_mode(
        &mut self,
        track_id: i64,
        title: &str,
        artist: &str,
        album: &str,
        rename_file_default: bool,
    ) {
        self.mode = InputMode::EditTag;
        self.edit_tag_track_id = Some(track_id);
        self.edit_tag_cursors = [title.len(), artist.len(), album.len()];
        self.edit_tag_inputs = [title.to_string(), artist.to_string(), album.to_string()];
        self.edit_tag_rename_file = rename_file_default;
        self.edit_tag_field = 0;
    }

    pub fn exit_edit_tag_mode(&mut self) {
        self.mode = InputMode::Normal;
        self.edit_tag_track_id = None;
        self.edit_tag_inputs = [String::new(), String::new(), String::new()];
        self.edit_tag_cursors = [0, 0, 0];
        self.edit_tag_rename_file = true;
        self.edit_tag_field = 0;
    }

    pub(crate) fn library_page_step(&self) -> usize {
        self.last_library_page_size.max(1)
    }

    pub(crate) fn active_track_selection(&self) -> usize {
        match self.active_tab {
            ActiveTab::Favorites => self.favorites_selected,
            ActiveTab::Queue => self.queue_selected,
            ActiveTab::Library | ActiveTab::Playlists => self.library_selected,
        }
    }

    pub(crate) fn set_active_track_selection(&mut self, index: usize) {
        match self.active_tab {
            ActiveTab::Favorites => self.favorites_selected = index,
            ActiveTab::Queue => self.queue_selected = index,
            ActiveTab::Library | ActiveTab::Playlists => self.library_selected = index,
        }
    }

    pub fn move_selection(&mut self, app: &App, delta: isize) {
        let len = self.visible_track_ids(app).len();

        if len == 0 {
            self.set_active_track_selection(0);
            return;
        }

        let current = self.active_track_selection() as isize;
        let next = current.saturating_add(delta).clamp(0, len as isize - 1);
        self.set_active_track_selection(next as usize);
    }

    pub fn jump_to_current_track(&mut self, app: &App) -> bool {
        let Some(current_id) = app.playback_state().current_track_id else {
            return false;
        };
        let ids = self.visible_track_ids(app);
        if let Some(pos) = ids.iter().position(|&id| id == current_id) {
            self.set_active_track_selection(pos);
            true
        } else {
            false
        }
    }
}
