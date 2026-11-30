use super::*;

impl UiState {
    pub(super) fn draw_library(&mut self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        let content_width = area.width.saturating_sub(4) as usize;
        let viewport_height = area.height.saturating_sub(2) as usize;
        if viewport_height > 0 {
            self.last_library_page_size = viewport_height;
        }
        let rows_len = self.ensure_library_rows_for_width(app, content_width);
        if rows_len == 0 {
            self.library_selected = 0;
        } else {
            self.library_selected = min(self.library_selected, rows_len - 1);
        }
        let selected = if rows_len == 0 {
            None
        } else {
            Some(self.library_selected)
        };
        let (start, end) = self.library_viewport_range(rows_len, viewport_height);

        let is_active = matches!(self.focus, FocusPanel::Library)
            || matches!(
                self.mode,
                InputMode::Search | InputMode::EditTag | InputMode::PlaylistModal
            );
        let mode_suffix = match self.mode {
            InputMode::Search => " [/]",
            InputMode::EditTag => " [edit]",
            InputMode::PlaylistModal => " [list]",
            InputMode::Normal => "",
        };

        let active_color = self.theme_library_color();
        let dim_color = self.theme_dim_color();
        let panel_bg = self.theme_library_panel_bg_color(is_active);
        let now_playing_color = self.theme_now_playing_row_color();

        let block = Block::default()
            .borders(Borders::ALL)
            .title(format!(" Library {}{}", rows_len, mode_suffix))
            .border_style(if is_active {
                Style::default().fg(active_color)
            } else {
                Style::default().fg(dim_color)
            })
            .style(Style::default().bg(panel_bg));

        let current_id = app.playback_state().current_track_id;
        let items: Vec<ListItem<'_>> = self.library_cached_render_rows[start..end]
            .iter()
            .enumerate()
            .map(|(offset, row)| {
                let id = self.library_cached_track_ids.get(start + offset).copied();
                if id.is_some() && id == current_id {
                    ListItem::new(row.as_str()).style(
                        Style::default()
                            .fg(now_playing_color)
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    ListItem::new(row.as_str())
                }
            })
            .collect();

        let mut state = ListState::default();
        state.select(selected.map(|idx| idx.saturating_sub(start)));

        let list = List::new(items)
            .block(block)
            .style(Style::default().bg(panel_bg))
            .highlight_style(
                Style::default()
                    .bg(active_color)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("-> ");

        f.render_stateful_widget(list, area, &mut state);
    }
}
