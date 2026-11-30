use super::*;
use crate::ui::state::PlaylistModalMode;

impl UiState {
    pub fn handle_key(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        let started = std::time::Instant::now();
        if key.kind != event::KeyEventKind::Press {
            return Ok(false);
        }

        if self.handle_alt_shortcuts(app, key) {
            return Ok(false);
        }

        if self.help_visible {
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter
            ) {
                self.help_visible = false;
                self.status = String::from("Closed help");
            }
            return Ok(false);
        }

        let should_quit = match self.mode {
            InputMode::Search => self.handle_search_input(app, key)?,
            InputMode::EditTag => self.handle_edit_tag_input(app, key)?,
            InputMode::Normal => {
                if self.active_tab == ActiveTab::Playlists
                    && matches!(
                        self.playlist_modal_mode,
                        PlaylistModalMode::CreatePlaylist
                            | PlaylistModalMode::RenamePlaylist
                            | PlaylistModalMode::ConfirmDeletePlaylist
                    )
                {
                    self.handle_playlist_submode_input(app, key);
                    false
                } else {
                    self.handle_normal_key(app, key)?
                }
            }
        };
        self.record_ui_action_latency(started.elapsed().as_micros());
        Ok(should_quit)
    }

    fn handle_alt_shortcuts(&mut self, app: &mut App, key: KeyEvent) -> bool {
        if !key.modifiers.contains(KeyModifiers::ALT) {
            return false;
        }

        match key.code {
            KeyCode::Char('0') => {
                self.set_visualizer_mode(VisualizerMode::Off);
                let _ = app.set_visualizer_mode_name(&VisualizerMode::Off.to_string());
                self.status = String::from("Visualizer: Off");
                true
            }
            KeyCode::Char('1') => {
                self.set_visualizer_mode(VisualizerMode::Cava);
                let _ = app.set_visualizer_mode_name(&VisualizerMode::Cava.to_string());
                self.status = String::from("Visualizer: Bars");
                true
            }
            KeyCode::Char('2') => {
                self.set_visualizer_mode(VisualizerMode::Clock);
                let _ = app.set_visualizer_mode_name(&VisualizerMode::Clock.to_string());
                self.status = String::from("Visualizer: Clock");
                true
            }
            KeyCode::Char('3') => {
                self.set_visualizer_mode(VisualizerMode::CMatrix);
                let _ = app.set_visualizer_mode_name(&VisualizerMode::CMatrix.to_string());
                self.status = String::from("Visualizer: CMatrix");
                true
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                let theme = self.cycle_theme();
                let _ = app.set_theme_name(&theme.to_string());
                self.status = format!("Theme: {}", theme);
                true
            }
            _ => false,
        }
    }
}
