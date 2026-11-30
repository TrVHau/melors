use super::*;
use crate::ui::input::text::{self, TextEditResult};
use crate::ui::state::PlaylistModalMode;

impl UiState {
    fn create_playlist_with_name(&mut self, app: &mut App, name: &str) -> Option<i64> {
        let msg = app.create_playlist_action(name).status_message();
        self.status = msg.text;
        if msg.code != "playlist.created" {
            return None;
        }

        let playlists = app.playlists();
        if playlists.is_empty() {
            self.status = String::from("Create playlist failed");
            return None;
        }
        self.playlist_selected = playlists.len() - 1;
        playlists.last().map(|p| p.id)
    }

    fn default_playlist_name(&self, app: &App) -> String {
        format!("Playlist {}", app.playlists().len() + 1)
    }

    pub(super) fn resolve_track_for_playlist_add(&mut self, app: &mut App) -> Option<i64> {
        let selected_library_track = self.selected_track_id(app);
        let current_playing_track = app.playback_state().current_track_id;
        selected_library_track.or(current_playing_track)
    }

    fn clear_playlist_text_input(&mut self) {
        self.playlist_rename_input.clear();
        self.playlist_input_cursor = 0;
    }

    fn set_playlist_text_input(&mut self, value: String) {
        self.playlist_input_cursor = value.len();
        self.playlist_rename_input = value;
    }

    fn handle_create_playlist_mode(&mut self, app: &mut App, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                self.clear_playlist_text_input();
                self.status = String::from("Create playlist cancelled");
            }
            KeyCode::Enter => {
                let requested_name = self.playlist_rename_input.trim().to_string();
                let Some(playlist_id) = self.create_playlist_with_name(app, &requested_name) else {
                    return;
                };

                if let Some(track_id) = self.playlist_add_track_id {
                    let msg = app
                        .add_playlist_item_action(playlist_id, track_id)
                        .status_message();
                    self.status = format!("{} (#{} <- #{})", msg.text, playlist_id, track_id);
                    self.exit_playlist_modal();
                } else {
                    self.playlist_modal_mode = PlaylistModalMode::BrowseItems;
                    self.playlist_item_selected = 0;
                    self.clear_playlist_text_input();
                }
            }
            _ => {
                let _ = text::apply_text_edit_key(
                    &mut self.playlist_rename_input,
                    &mut self.playlist_input_cursor,
                    key,
                );
            }
        }
    }

    fn handle_rename_playlist_mode(&mut self, app: &mut App, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                self.clear_playlist_text_input();
                self.status = String::from("Rename cancelled");
            }
            KeyCode::Enter => {
                let Some(playlist_id) = self.selected_playlist_id(app) else {
                    self.status = String::from("No playlist selected");
                    self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                    self.clear_playlist_text_input();
                    return;
                };

                let msg = app
                    .rename_playlist_action(playlist_id, &self.playlist_rename_input)
                    .status_message();
                self.status = msg.text;
                self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                self.clear_playlist_text_input();
            }
            _ => {
                let _ = text::apply_text_edit_key(
                    &mut self.playlist_rename_input,
                    &mut self.playlist_input_cursor,
                    key,
                );
            }
        }
    }

    fn handle_delete_playlist_confirmation(&mut self, app: &mut App, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                self.status = String::from("Delete cancelled");
            }
            KeyCode::Enter | KeyCode::Char('x') => {
                let Some(playlist_id) = self.selected_playlist_id(app) else {
                    self.status = String::from("Select a playlist to delete");
                    self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                    return;
                };

                let msg = app.delete_playlist_action(playlist_id).status_message();
                self.status = msg.text;

                let playlists_len = app.playlists().len();
                self.playlist_selected = self.playlist_selected.min(playlists_len);
                self.playlist_item_selected = 0;
                self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
            }
            _ => {}
        }
    }

    fn handle_playlist_browse_enter(&mut self, app: &mut App) {
        if let Some(track_id) = self.playlist_add_track_id {
            let playlist_id = if let Some(playlist_id) = self.selected_playlist_id(app) {
                playlist_id
            } else {
                let default_name = self.default_playlist_name(app);
                self.set_playlist_text_input(default_name);
                self.playlist_modal_mode = PlaylistModalMode::CreatePlaylist;
                self.status = String::from("Name the new playlist");
                return;
            };

            let msg = app
                .add_playlist_item_action(playlist_id, track_id)
                .status_message();
            self.status = format!("{} (#{} <- #{})", msg.text, playlist_id, track_id);
            self.exit_playlist_modal();
            return;
        }

        if let Some(playlist_id) = self.selected_playlist_id(app) {
            self.playlist_modal_mode = PlaylistModalMode::BrowseItems;
            self.playlist_item_selected = 0;
            self.status = format!("Opened playlist #{}", playlist_id);
        } else {
            let default_name = self.default_playlist_name(app);
            self.set_playlist_text_input(default_name);
            self.playlist_modal_mode = PlaylistModalMode::CreatePlaylist;
            self.status = String::from("Name the new playlist");
        }
    }

    fn remove_selected_playlist_item(&mut self, app: &mut App) {
        let Some(playlist_id) = self.selected_playlist_id(app) else {
            self.status = String::from("No playlist selected");
            return;
        };

        let items = app.playlist_items(playlist_id);
        if items.is_empty() {
            self.status = String::from("Playlist is empty");
            return;
        }

        let idx = self.playlist_item_selected.min(items.len() - 1);
        let order_index = items[idx].order_index;
        let msg = app
            .remove_playlist_item_action(playlist_id, order_index)
            .status_message();
        self.status = msg.text;

        let remaining = app.playlist_items(playlist_id).len();
        self.playlist_item_selected = if remaining == 0 {
            0
        } else {
            self.playlist_item_selected.min(remaining - 1)
        };
    }

    fn start_playlist_rename(&mut self, app: &App) {
        let Some(playlist_id) = self.selected_playlist_id(app) else {
            self.status = String::from("Select a playlist to rename");
            return;
        };

        if let Some(playlist) = app.playlists().iter().find(|p| p.id == playlist_id) {
            self.set_playlist_text_input(playlist.name.clone());
            self.playlist_modal_mode = PlaylistModalMode::RenamePlaylist;
            self.status = format!("Rename playlist #{}", playlist_id);
        }
    }

    fn request_delete_selected_playlist(&mut self, app: &App) {
        if self.playlist_add_track_id.is_some() {
            return;
        }

        let Some(playlist_id) = self.selected_playlist_id(app) else {
            self.status = String::from("Select a playlist to delete");
            return;
        };

        let playlist_name = app
            .playlists()
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .map(|playlist| playlist.name.as_str())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("#{}", playlist_id));
        self.playlist_modal_mode = PlaylistModalMode::ConfirmDeletePlaylist;
        self.status = format!("Delete playlist {}?", playlist_name);
    }

    pub(crate) fn step_edit_tag_field(&mut self, forward: bool) {
        self.edit_tag_field = if forward {
            (self.edit_tag_field + 1) % 3
        } else {
            (self.edit_tag_field + 2) % 3
        };
        let field = self.edit_tag_field;
        self.edit_tag_cursors[field] =
            text::clamp_cursor(&self.edit_tag_inputs[field], self.edit_tag_cursors[field]);
    }

    pub(super) fn handle_edit_tag_input(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                self.exit_edit_tag_mode();
                self.status = String::from("Edit tags cancelled");
            }
            KeyCode::Tab => {
                self.step_edit_tag_field(true);
            }
            KeyCode::BackTab => {
                self.step_edit_tag_field(false);
            }
            KeyCode::Enter => {
                if let Some(track_id) = self.edit_tag_track_id {
                    let title = self.edit_tag_inputs[0].trim().to_string();
                    if let Err(msg) = Self::validate_tag_edit_fields(&title) {
                        self.status = format!("Save failed: {}", msg);
                        return Ok(false);
                    }

                    let artist = self.edit_tag_inputs[1].trim().to_string();
                    let album = self.edit_tag_inputs[2].trim().to_string();
                    match app.write_track_tags(track_id, &title, &artist, &album) {
                        Ok(()) => {
                            self.status = format!("Tags saved for #{}", track_id);
                            self.exit_edit_tag_mode();
                        }
                        Err(e) => {
                            self.status = format!("Save failed: {} (fix fields and retry)", e);
                            return Ok(false);
                        }
                    }
                }
            }
            _ => {
                let field = self.edit_tag_field;
                let _ = text::apply_text_edit_key(
                    &mut self.edit_tag_inputs[field],
                    &mut self.edit_tag_cursors[field],
                    key,
                );
            }
        }
        Ok(false)
    }

    pub(super) fn handle_search_input(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {
                self.exit_search_mode();
                self.status = String::from("Back to normal mode");
            }
            KeyCode::Enter => {
                self.play_selected(app)?;
                self.exit_search_mode();
                self.status = String::from("Play from search results");
            }
            KeyCode::Down => self.move_selection(app, 1),
            KeyCode::Up => self.move_selection(app, -1),
            KeyCode::Char('n') if ctrl => self.move_selection(app, 1),
            KeyCode::Char('p') if ctrl => self.move_selection(app, -1),
            KeyCode::PageDown => {
                let step = self.library_page_step() as isize;
                self.move_selection(app, step);
            }
            KeyCode::PageUp => {
                let step = self.library_page_step() as isize;
                self.move_selection(app, -step);
            }
            _ => {
                if text::apply_text_edit_key(&mut self.search_input, &mut self.search_cursor, key)
                    == TextEditResult::Modified
                {
                    self.library_selected = 0;
                    self.search_warning = Self::search_warning_for_query(&self.search_input);
                }
            }
        }
        Ok(false)
    }

    fn move_active_playlist_list(&mut self, app: &App, delta: isize) {
        match self.playlist_modal_mode {
            PlaylistModalMode::BrowsePlaylists => self.move_playlist_selection(app, delta),
            PlaylistModalMode::BrowseItems => self.move_playlist_item_selection(app, delta),
            PlaylistModalMode::CreatePlaylist
            | PlaylistModalMode::RenamePlaylist
            | PlaylistModalMode::ConfirmDeletePlaylist => {}
        }
    }

    pub(super) fn handle_playlist_modal_input(
        &mut self,
        app: &mut App,
        key: KeyEvent,
    ) -> Result<bool> {
        if self.playlist_modal_mode == PlaylistModalMode::CreatePlaylist {
            self.handle_create_playlist_mode(app, key);
            return Ok(false);
        }

        if self.playlist_modal_mode == PlaylistModalMode::RenamePlaylist {
            self.handle_rename_playlist_mode(app, key);
            return Ok(false);
        }

        if self.playlist_modal_mode == PlaylistModalMode::ConfirmDeletePlaylist {
            self.handle_delete_playlist_confirmation(app, key);
            return Ok(false);
        }

        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => match self.playlist_modal_mode {
                PlaylistModalMode::BrowseItems => {
                    self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
                    self.playlist_item_selected = 0;
                    self.status = String::from("Back to playlists");
                }
                PlaylistModalMode::BrowsePlaylists => {
                    self.exit_playlist_modal();
                    self.status = String::from("Closed playlist modal");
                }
                PlaylistModalMode::CreatePlaylist => unreachable!(),
                PlaylistModalMode::RenamePlaylist => unreachable!(),
                PlaylistModalMode::ConfirmDeletePlaylist => unreachable!(),
            },
            KeyCode::Char('l') if !ctrl => {
                self.exit_playlist_modal();
                self.status = String::from("Closed playlist modal");
            }
            KeyCode::Char('?') if !ctrl => {
                self.help_visible = true;
                self.status = String::from("Help");
            }
            KeyCode::Down | KeyCode::Char('j') if !ctrl => {
                self.move_active_playlist_list(app, 1);
            }
            KeyCode::Up | KeyCode::Char('k') if !ctrl => {
                self.move_active_playlist_list(app, -1);
            }
            KeyCode::PageDown => {
                let step = self.library_page_step() as isize;
                self.move_active_playlist_list(app, step);
            }
            KeyCode::Char('d') if ctrl => {
                let step = self.library_page_step() as isize;
                self.move_active_playlist_list(app, step);
            }
            KeyCode::PageUp => {
                let step = self.library_page_step() as isize;
                self.move_active_playlist_list(app, -step);
            }
            KeyCode::Char('u') if ctrl => {
                let step = self.library_page_step() as isize;
                self.move_active_playlist_list(app, -step);
            }
            KeyCode::Home | KeyCode::Char('g') if !ctrl => {
                self.move_active_playlist_list(app, isize::MIN);
            }
            KeyCode::End | KeyCode::Char('G') if !ctrl => {
                self.move_active_playlist_list(app, isize::MAX);
            }
            KeyCode::Enter => match self.playlist_modal_mode {
                PlaylistModalMode::BrowsePlaylists => {
                    self.handle_playlist_browse_enter(app);
                }
                PlaylistModalMode::BrowseItems => {
                    let Some(playlist_id) = self.selected_playlist_id(app) else {
                        self.status = String::from("No playlist selected");
                        return Ok(false);
                    };
                    let result = app.play_from_playlist_action(
                        playlist_id,
                        Some(self.selected_playlist_item_index()),
                    );
                    let msg = result.status_message();
                    self.status = msg.text;
                }
                PlaylistModalMode::CreatePlaylist => unreachable!(),
                PlaylistModalMode::RenamePlaylist => unreachable!(),
                PlaylistModalMode::ConfirmDeletePlaylist => unreachable!(),
            },
            KeyCode::Char('d') if !ctrl => {
                if self.playlist_modal_mode != PlaylistModalMode::BrowseItems {
                    return Ok(false);
                }
                self.remove_selected_playlist_item(app);
            }
            KeyCode::Char('r') if !ctrl => {
                if self.playlist_modal_mode != PlaylistModalMode::BrowsePlaylists {
                    return Ok(false);
                }
                self.start_playlist_rename(app);
            }
            KeyCode::Char('x') if !ctrl => {
                if self.playlist_modal_mode != PlaylistModalMode::BrowsePlaylists {
                    return Ok(false);
                }
                self.request_delete_selected_playlist(app);
            }
            _ => {}
        }
        Ok(false)
    }

    pub(crate) fn search_warning_for_query(raw_query: &str) -> Option<String> {
        for token in raw_query.split_whitespace() {
            let Some((key, value)) = token.split_once(':') else {
                continue;
            };
            if value.trim().is_empty() {
                continue;
            }
            let key = key.to_ascii_lowercase();
            match key.as_str() {
                "artist" | "album" => {}
                "fav" | "favorite" => {
                    if !App::is_valid_favorite_value(value) {
                        return Some(format!(
                            "Invalid favorite filter `{}`; using fallback search",
                            token
                        ));
                    }
                }
                _ => return Some(format!("Unknown filter `{}`; using fallback search", key)),
            }
        }
        None
    }

    pub(crate) fn validate_tag_edit_fields(title: &str) -> std::result::Result<(), &'static str> {
        if title.trim().is_empty() {
            return Err("title cannot be empty");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_warning_detects_invalid_favorite_token() {
        let warning = UiState::search_warning_for_query("fav:maybe test");
        assert!(warning.is_some());
    }

    #[test]
    fn search_warning_detects_unknown_filter_token() {
        let warning = UiState::search_warning_for_query("genre:rock");
        assert!(warning.is_some());
    }

    #[test]
    fn search_warning_none_for_supported_filters() {
        let warning = UiState::search_warning_for_query("artist:radiohead album:kid fav:true");
        assert!(warning.is_none());
        assert!(UiState::search_warning_for_query("fav:y fav:off").is_none());
    }

    #[test]
    fn edit_tag_field_steps_forward_and_backward() {
        let mut state = UiState::new();
        assert_eq!(state.edit_tag_field, 0);
        state.step_edit_tag_field(false);
        assert_eq!(state.edit_tag_field, 2);
        state.step_edit_tag_field(false);
        assert_eq!(state.edit_tag_field, 1);
        state.step_edit_tag_field(true);
        assert_eq!(state.edit_tag_field, 2);
        state.step_edit_tag_field(true);
        assert_eq!(state.edit_tag_field, 0);
    }

    #[test]
    fn tag_validation_rejects_empty_title() {
        assert!(UiState::validate_tag_edit_fields("").is_err());
    }
}
