use super::*;
use std::fs::OpenOptions;
use std::io::Write;

const RESERVED_KEYS: &[char] = &[
    'q', 's', 'S', 'r', 'R', 'f', 'a', 'A', 'e', 'u', 'x', 't', 'T', 'n', 'p', 'j', 'k', 'g', 'G',
    'c', 'm', 'o', 'w', 'W', 'v', 'z', '1', '2', '3', '4', '/', '?',
];
const PLAYLIST_MODAL_TOGGLE_KEY: char = 'l';
const LATENCY_LOG_SAMPLE_WINDOW: u64 = 200;
const LATENCY_LOG_PATH: &str = "/tmp/melors-ui-latency.log";

impl UiState {
    pub fn assert_keymap_compatibility() {
        debug_assert!(
            !RESERVED_KEYS.contains(&PLAYLIST_MODAL_TOGGLE_KEY),
            "playlist modal key conflicts with reserved key bindings",
        );
    }

    pub fn enter_playlists_tab(&mut self, app: Option<&App>) {
        if self.active_tab != ActiveTab::Playlists {
            self.playlist_return_tab = self.active_tab;
        }
        self.active_tab = ActiveTab::Playlists;
        self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
        self.playlist_item_selected = 0;
        self.playlist_item_scroll_offset = 0;
        self.playlist_rename_input.clear();
        self.playlist_input_cursor = 0;
        self.playlist_add_track_id = None;

        if let Some(app) = app
            && let Some(last_id) = app.playback_state().last_playlist_id
            && let Some(pos) = app.playlists().iter().position(|p| p.id == last_id)
        {
            self.playlist_selected = pos;
        }
    }

    pub fn exit_playlists_tab(&mut self) {
        self.active_tab = if self.playlist_return_tab == ActiveTab::Playlists {
            ActiveTab::Library
        } else {
            self.playlist_return_tab
        };
        self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
        self.playlist_item_selected = 0;
        self.playlist_item_scroll_offset = 0;
        self.playlist_rename_input.clear();
        self.playlist_input_cursor = 0;
        self.playlist_add_track_id = None;
    }

    pub fn selected_playlist_id(&self, app: &App) -> Option<i64> {
        let playlists = app.playlists();
        if playlists.is_empty() || self.playlist_selected >= playlists.len() {
            return None;
        }
        let idx = self.playlist_selected.min(playlists.len() - 1);
        playlists.get(idx).map(|p| p.id)
    }

    pub fn selected_playlist_item_index(&self) -> usize {
        self.playlist_item_selected
    }

    pub fn track_label_by_id(&self, app: &App, track_id: i64) -> String {
        app.track_by_id(track_id)
            .map(|track| {
                format!(
                    "{} - {}",
                    track.artist.as_deref().unwrap_or("Unknown Artist"),
                    track.title
                )
            })
            .unwrap_or_else(|| String::from("Unknown Track"))
    }

    pub fn move_playlist_selection(&mut self, app: &App, delta: isize) {
        let playlists = app.playlists();
        let len = playlists.len().saturating_add(1);
        let next = (self.playlist_selected as isize)
            .saturating_add(delta)
            .clamp(0, len as isize - 1);
        self.playlist_selected = next as usize;
    }

    pub fn move_playlist_item_selection(&mut self, app: &App, delta: isize) {
        let Some(playlist_id) = self.selected_playlist_id(app) else {
            self.playlist_item_selected = 0;
            return;
        };
        let len = app.playlist_items(playlist_id).len();
        if len == 0 {
            self.playlist_item_selected = 0;
            return;
        }
        let next = (self.playlist_item_selected as isize)
            .saturating_add(delta)
            .clamp(0, len as isize - 1);
        self.playlist_item_selected = next as usize;
    }

    pub fn record_ui_action_latency(&mut self, elapsed_micros: u128) {
        self.playlist_action_latency_samples =
            self.playlist_action_latency_samples.saturating_add(1);
        self.playlist_action_latency_total_micros = self
            .playlist_action_latency_total_micros
            .saturating_add(elapsed_micros);
        self.playlist_action_latency_max_micros =
            self.playlist_action_latency_max_micros.max(elapsed_micros);

        if self
            .playlist_action_latency_samples
            .is_multiple_of(LATENCY_LOG_SAMPLE_WINDOW)
            && std::env::var_os("MELORS_UI_LATENCY_LOG").is_some()
        {
            let avg = self.playlist_action_latency_total_micros
                / self.playlist_action_latency_samples as u128;
            let _ = append_latency_log(format!(
                "[melors.ui.latency] samples={} avg_us={} max_us={}\n",
                self.playlist_action_latency_samples, avg, self.playlist_action_latency_max_micros
            ));
        }
    }
}

fn append_latency_log(line: String) -> std::io::Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(LATENCY_LOG_PATH)?;
    file.write_all(line.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keymap_guard_allows_playlist_toggle_binding() {
        UiState::assert_keymap_compatibility();
    }

    #[test]
    fn playlists_tab_enter_exit_is_deterministic() {
        let mut state = UiState::new();
        state.active_tab = ActiveTab::Favorites;
        state.enter_playlists_tab(None);
        assert_eq!(state.active_tab, ActiveTab::Playlists);
        assert_eq!(state.playlist_return_tab, ActiveTab::Favorites);
        assert_eq!(
            state.playlist_modal_mode,
            PlaylistModalMode::BrowsePlaylists
        );

        state.exit_playlists_tab();
        assert_eq!(state.active_tab, ActiveTab::Favorites);
    }

    #[test]
    fn selected_playlist_id_returns_none_for_new_playlist_row() {
        let app = App::boot().expect("boot app");
        let playlists = app.playlists();
        let state = UiState {
            playlist_selected: playlists.len(),
            ..UiState::new()
        };

        let selected = state.selected_playlist_id(&app);
        assert!(selected.is_none());
    }

    #[test]
    fn playlist_selection_can_advance_to_new_playlist_row() {
        let mut state = UiState::new();
        let app = App::boot().expect("boot app");
        let playlists = app.playlists();

        state.playlist_selected = playlists.len().saturating_sub(1);
        state.move_playlist_selection(&app, 1);

        assert_eq!(state.playlist_selected, playlists.len());
    }
}
