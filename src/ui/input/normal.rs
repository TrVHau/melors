use super::*;
use crate::ui::state::PlaylistModalMode;

impl UiState {
    fn handle_global_normal_keys(&mut self, app: &mut App, key: KeyEvent) -> Result<Option<bool>> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            return Ok(None);
        }

        match key.code {
            KeyCode::Char('q') => Ok(Some(true)),
            KeyCode::Char('?') => {
                self.help_visible = true;
                self.status = String::from("Help");
                Ok(Some(false))
            }
            KeyCode::Char('v') => {
                let next = self.visualizer_mode.cycle();
                self.apply_visualizer_mode(app, next);
                Ok(Some(false))
            }
            KeyCode::Char('T') => {
                self.apply_next_theme(app);
                Ok(Some(false))
            }
            KeyCode::Char('z') => {
                self.zen_mode = true;
                self.status = String::from("Zen mode");
                Ok(Some(false))
            }
            KeyCode::Char('S') => {
                self.apply_sleep_timer_cycle(app);
                Ok(Some(false))
            }
            KeyCode::Char('o') => {
                self.sort_mode = self.sort_mode.cycle();
                let _ = app.set_sort_mode_name(&self.sort_mode.to_string());
                self.status = format!("Sort: {}", self.sort_mode);
                Ok(Some(false))
            }
            KeyCode::Char('1') => {
                self.switch_tab(app, ActiveTab::Library);
                self.status = String::from("Library");
                Ok(Some(false))
            }
            KeyCode::Char('2') => {
                self.switch_tab(app, ActiveTab::Favorites);
                self.status = String::from("Favorites");
                Ok(Some(false))
            }
            KeyCode::Char('3') => {
                self.enter_playlists_tab(Some(app));
                let _ = app.set_active_tab_name(&ActiveTab::Playlists.to_string());
                self.status = String::from("Playlists");
                Ok(Some(false))
            }
            KeyCode::Char('4') => {
                self.switch_tab(app, ActiveTab::Queue);
                self.status = String::from("Queue");
                Ok(Some(false))
            }
            KeyCode::Tab => {
                let next = self.active_tab.next();
                if next == ActiveTab::Playlists {
                    self.enter_playlists_tab(Some(app));
                    let _ = app.set_active_tab_name(&ActiveTab::Playlists.to_string());
                } else {
                    self.switch_tab(app, next);
                }
                self.status = format!("{next}");
                Ok(Some(false))
            }
            KeyCode::BackTab => {
                let prev = self.active_tab.prev();
                if prev == ActiveTab::Playlists {
                    self.enter_playlists_tab(Some(app));
                    let _ = app.set_active_tab_name(&ActiveTab::Playlists.to_string());
                } else {
                    self.switch_tab(app, prev);
                }
                self.status = format!("{prev}");
                Ok(Some(false))
            }
            KeyCode::Char('l') => {
                if self.active_tab == ActiveTab::Playlists {
                    self.exit_playlists_tab();
                    let tab = self.active_tab;
                    let _ = app.set_active_tab_name(&tab.to_string());
                    self.status = format!("{tab}");
                } else {
                    self.enter_playlists_tab(Some(app));
                    let _ = app.set_active_tab_name(&ActiveTab::Playlists.to_string());
                    self.status = String::from("Playlists");
                }
                Ok(Some(false))
            }
            KeyCode::Char('/') | KeyCode::Char('s') => {
                self.enter_search_mode();
                self.status = String::from("Search");
                Ok(Some(false))
            }
            _ => Ok(None),
        }
    }

    pub(super) fn handle_normal_playback_controls(
        &mut self,
        app: &mut App,
        key: KeyEvent,
    ) -> Result<bool> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            return Ok(false);
        }

        match key.code {
            KeyCode::Char(' ') => {
                let paused = app.toggle_play_pause()?;
                self.status = if paused {
                    String::from("Paused")
                } else {
                    String::from("Playing")
                };
            }
            KeyCode::Char('n') => {
                app.next_track()?;
                self.status = String::from("Next track");
            }
            KeyCode::Char('p') => {
                app.prev_track()?;
                self.status = String::from("Previous track");
            }
            KeyCode::Left | KeyCode::Right => {
                let step = if key.modifiers.contains(KeyModifiers::SHIFT) {
                    10
                } else {
                    5
                };
                let delta = if matches!(key.code, KeyCode::Left) {
                    -step
                } else {
                    step
                };
                app.seek(delta)?;
                self.status = if delta > 0 {
                    format!("Seek +{delta}s")
                } else {
                    format!("Seek {delta}s")
                };
            }
            KeyCode::Char('e') => {
                let mode = app.toggle_repeat()?;
                self.status = format!("Repeat: {mode}");
            }
            KeyCode::Char('u') => {
                let on = app.toggle_shuffle()?;
                self.status = if on {
                    String::from("Shuffle: On")
                } else {
                    String::from("Shuffle: Off")
                };
            }
            KeyCode::Char(']') | KeyCode::Char('[') => {
                let delta = if matches!(key.code, KeyCode::Char(']')) {
                    0.05
                } else {
                    -0.05
                };
                let volume = app.adjust_volume(delta)?;
                self.status = if app.is_muted() {
                    format!("Volume: {volume}% [MUTED]")
                } else {
                    format!("Volume: {volume}%")
                };
            }
            KeyCode::Char('m') => {
                let muted = app.toggle_mute()?;
                self.status = if muted {
                    String::from("Muted")
                } else {
                    format!("Unmuted ({}%)", app.volume_percent())
                };
            }
            _ => return Ok(false),
        }

        Ok(true)
    }

    fn handle_list_navigation(&mut self, app: &mut App, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let delta = match key.code {
            KeyCode::Down | KeyCode::Char('j') if !ctrl => 1,
            KeyCode::Up | KeyCode::Char('k') if !ctrl => -1,
            KeyCode::PageDown => self.library_page_step() as isize,
            KeyCode::Char('d') if ctrl => self.library_page_step() as isize,
            KeyCode::PageUp => -(self.library_page_step() as isize),
            KeyCode::Char('u') if ctrl => -(self.library_page_step() as isize),
            KeyCode::Home | KeyCode::Char('g') if !ctrl => isize::MIN,
            KeyCode::End | KeyCode::Char('G') if !ctrl => isize::MAX,
            _ => return false,
        };

        if self.active_tab == ActiveTab::Playlists {
            self.move_active_playlist_list(app, delta);
        } else {
            self.move_selection(app, delta);
        }
        true
    }

    fn enter_unified_tag_mode_for_selected_track(&mut self, app: &mut App) {
        if let Some(track_id) = self.selected_track_id(app)
            && let Some(track) = app.track_by_id(track_id)
        {
            let title = track.title.clone();
            let artist = track.artist.clone().unwrap_or_default();
            let album = track.album.clone().unwrap_or_default();
            self.enter_edit_tag_mode(track_id, &title, &artist, &album, true);
            self.status = String::from("Edit metadata");
        }
    }

    fn quick_add_selected_track_to_playlist(&mut self, app: &mut App) {
        let track_id = self.resolve_track_for_playlist_add(app);
        let Some(track_id) = track_id else {
            self.status = String::from("No track selected to add");
            return;
        };

        self.enter_playlists_tab(Some(app));
        self.playlist_add_track_id = Some(track_id);
        let track_label = self.track_label_by_id(app, track_id);
        self.status = format!("Select playlist for {}", track_label);
    }

    fn handle_shared_track_actions(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            return Ok(false);
        }

        match key.code {
            KeyCode::Char('c') => {
                if self.jump_to_current_track(app) {
                    self.status = String::from("Jumped to current track");
                } else {
                    self.status = String::from("Current track not in view");
                }
            }
            KeyCode::Char('R') => {
                self.status = if app.begin_scan() {
                    String::from("Rescan started...")
                } else {
                    String::from("Rescan already running")
                };
            }
            KeyCode::Char('r') if self.active_tab != ActiveTab::Playlists => {
                self.status = if app.begin_scan() {
                    String::from("Rescan started...")
                } else {
                    String::from("Rescan already running")
                };
            }
            KeyCode::Char('f') => {
                if let Some(track_id) = self.selected_track_id(app) {
                    let label = self.track_label_by_id(app, track_id);
                    app.toggle_favorite(track_id)?;
                    let is_fav = app.track_by_id(track_id).is_some_and(|t| t.favorite);
                    self.status = if is_fav {
                        format!("Favorited: {}", label)
                    } else {
                        format!("Unfavorited: {}", label)
                    };
                }
            }
            KeyCode::Char('a') => {
                self.quick_add_selected_track_to_playlist(app);
            }
            KeyCode::Char('w') if self.active_tab != ActiveTab::Queue => {
                if let Some(track_id) = self.selected_track_id(app) {
                    let added = app.enqueue_track(track_id)?;
                    self.status = if added {
                        String::from("Added to queue")
                    } else {
                        String::from("Already in queue")
                    };
                }
            }
            KeyCode::Char('W') if self.active_tab != ActiveTab::Queue => {
                if let Some(track_id) = self.selected_track_id(app) {
                    let queued = app.enqueue_next_track(track_id)?;
                    self.status = if queued {
                        String::from("Queued to play next")
                    } else {
                        String::from("Track is already playing")
                    };
                }
            }
            KeyCode::Char('A') if self.active_tab != ActiveTab::Queue => {
                let ids = self.visible_track_ids(app);
                let added = app.enqueue_tracks_batch(&ids)?;
                self.status = if added > 0 {
                    format!(
                        "Queued {} tracks ({} in queue)",
                        added,
                        app.queue_ids().len()
                    )
                } else {
                    String::from("All visible tracks already in queue")
                };
            }
            KeyCode::Char('t') => {
                self.enter_unified_tag_mode_for_selected_track(app);
            }
            _ => return Ok(false),
        }

        Ok(true)
    }

    fn handle_queue_tab_actions(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            return Ok(false);
        }

        let len = app.queue_ids().len();
        match key.code {
            KeyCode::Enter => {
                self.play_selected(app)?;
            }
            KeyCode::Char('d') | KeyCode::Delete => {
                if len == 0 {
                    return Ok(true);
                }
                let idx = self.queue_selected.min(len - 1);
                if let Some(removed_id) = app.remove_from_queue_at(idx)? {
                    let new_len = app.queue_ids().len();
                    self.queue_selected = if new_len == 0 {
                        0
                    } else {
                        idx.min(new_len - 1)
                    };
                    self.status = format!(
                        "Removed from queue: {}",
                        self.track_label_by_id(app, removed_id)
                    );
                }
            }
            KeyCode::Char('K') => {
                if len >= 2 {
                    let idx = self.queue_selected.min(len - 1);
                    if idx > 0 && app.move_queue_item(idx, idx - 1)? {
                        self.queue_selected = idx - 1;
                        self.status = String::from("Moved up in queue");
                    }
                }
            }
            KeyCode::Char('J') => {
                if len >= 2 {
                    let idx = self.queue_selected.min(len - 1);
                    if idx + 1 < len && app.move_queue_item(idx, idx + 1)? {
                        self.queue_selected = idx + 1;
                        self.status = String::from("Moved down in queue");
                    }
                }
            }
            KeyCode::Char('C') => {
                app.clear_queue()?;
                self.queue_selected = 0;
                self.status = String::from("Cleared queue");
            }
            _ => return Ok(false),
        }

        Ok(true)
    }

    pub(super) fn handle_normal_key(&mut self, app: &mut App, key: KeyEvent) -> Result<bool> {
        if let Some(should_quit) = self.handle_global_normal_keys(app, key)? {
            return Ok(should_quit);
        }

        if self.handle_normal_playback_controls(app, key)? {
            return Ok(false);
        }

        if self.handle_list_navigation(app, key) {
            return Ok(false);
        }

        match self.active_tab {
            ActiveTab::Playlists => {
                if self.handle_playlists_browse_key(app, key) {
                    return Ok(false);
                }
                if self.playlist_modal_mode == PlaylistModalMode::BrowseItems {
                    let _ = self.handle_shared_track_actions(app, key)?;
                }
            }
            ActiveTab::Queue => {
                if self.handle_queue_tab_actions(app, key)? {
                    return Ok(false);
                }
                let _ = self.handle_shared_track_actions(app, key)?;
            }
            ActiveTab::Library | ActiveTab::Favorites => {
                if key.code == KeyCode::Enter {
                    self.play_selected(app)?;
                    return Ok(false);
                }
                let _ = self.handle_shared_track_actions(app, key)?;
            }
        }

        Ok(false)
    }
}
