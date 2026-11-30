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
                if self.zen_mode {
                    self.handle_zen_key(app, key)?
                } else if self.active_tab == ActiveTab::Playlists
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

    pub(super) fn apply_visualizer_mode(&mut self, app: &mut App, mode: VisualizerMode) {
        self.set_visualizer_mode(mode);
        let _ = app.set_visualizer_mode_name(&mode.to_string());
        let label = match mode {
            VisualizerMode::Off => "Off",
            VisualizerMode::Cava => "Spectrum",
            VisualizerMode::Clock => "Clock",
            VisualizerMode::CMatrix => "CMatrix",
        };
        self.status = format!("Visualizer: {label}");
    }

    pub(super) fn apply_next_theme(&mut self, app: &mut App) {
        let theme = self.cycle_theme();
        let _ = app.set_theme_name(&theme.to_string());
        self.status = format!("Theme: {theme}");
    }

    fn handle_zen_key(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if !ctrl {
            match key.code {
                KeyCode::Char('q') => return Ok(true),
                KeyCode::Esc | KeyCode::Char('z') => {
                    self.zen_mode = false;
                    self.status = String::from("Exited Zen mode");
                    return Ok(false);
                }
                KeyCode::Char('?') => {
                    self.help_visible = true;
                    self.status = String::from("Help");
                    return Ok(false);
                }
                KeyCode::Char('v') => {
                    let next = self.visualizer_mode.cycle();
                    self.apply_visualizer_mode(app, next);
                    return Ok(false);
                }
                KeyCode::Char('T') => {
                    self.apply_next_theme(app);
                    return Ok(false);
                }
                _ => {}
            }
        }
        let _ = self.handle_normal_playback_controls(app, key)?;
        Ok(false)
    }

    fn handle_alt_shortcuts(&mut self, app: &mut App, key: KeyEvent) -> bool {
        if !key.modifiers.contains(KeyModifiers::ALT) {
            return false;
        }

        match key.code {
            KeyCode::Char('0') => {
                self.apply_visualizer_mode(app, VisualizerMode::Off);
                true
            }
            KeyCode::Char('1') => {
                self.apply_visualizer_mode(app, VisualizerMode::Cava);
                true
            }
            KeyCode::Char('2') => {
                self.apply_visualizer_mode(app, VisualizerMode::Clock);
                true
            }
            KeyCode::Char('3') => {
                self.apply_visualizer_mode(app, VisualizerMode::CMatrix);
                true
            }
            KeyCode::Char('t') | KeyCode::Char('T') => {
                self.apply_next_theme(app);
                true
            }
            _ => false,
        }
    }
}
