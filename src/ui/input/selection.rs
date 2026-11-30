use super::*;

impl UiState {
    pub(super) fn play_selected(&mut self, app: &mut App) -> Result<()> {
        let Some(track_id) = self.selected_track_id(app) else {
            return Ok(());
        };

        match self.active_tab {
            ActiveTab::Queue => app.play_track(track_id)?,
            ActiveTab::Library | ActiveTab::Favorites => {
                let context_ids = self.visible_track_ids(app);
                app.play_track_in_context(track_id, &context_ids, None)?;
            }
            ActiveTab::Playlists => {
                if let Some(playlist_id) = self.selected_playlist_id(app) {
                    let result = app.play_from_playlist_action(
                        playlist_id,
                        Some(self.selected_playlist_item_index()),
                    );
                    self.status = result.status_message().text;
                    return Ok(());
                }
            }
        }

        let label = self.track_label_by_id(app, track_id);
        self.status = format!("Playing {}", label);
        Ok(())
    }
}
