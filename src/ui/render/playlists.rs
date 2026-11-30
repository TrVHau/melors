use super::*;

impl UiState {
    pub(super) fn draw_playlists_tab(&mut self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        let playlists = app.playlists();
        self.playlist_selected = self.playlist_selected.min(playlists.len());

        if self.playlist_modal_mode == PlaylistModalMode::BrowseItems {
            self.draw_playlist_items_view(f, area, app, playlists);
        } else {
            self.draw_playlists_browser_view(f, area, app, playlists);
        }
    }

    fn draw_playlists_browser_view(
        &mut self,
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        app: &App,
        playlists: &[crate::services::storage::Playlist],
    ) {
        let bg = self.theme_panel_bg_color();
        let inner = Rect {
            x: area.x.saturating_add(1),
            y: area.y,
            width: area.width.saturating_sub(2),
            height: area.height,
        };
        if inner.width < 10 || inner.height == 0 {
            return;
        }

        let show_header = inner.height >= 5;
        let (header_area, list_area) = if show_header {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(2), Constraint::Min(1)])
                .split(inner);
            (Some(chunks[0]), chunks[1])
        } else {
            (None, inner)
        };

        let inner_w = inner.width as usize;
        let marker_col = 2usize; // "▶ " or "  "
        let dur_col = 8usize;
        let count_col = 10usize;
        let fixed_cols = marker_col + 1 + count_col + 1 + dur_col;
        let name_col = inner_w.saturating_sub(fixed_cols).max(8);

        if let Some(hdr) = header_area {
            let title_text = if let Some(track_id) = self.playlist_add_track_id {
                format!(
                    " Add to playlist: {}",
                    self.track_label_by_id(app, track_id)
                )
            } else {
                format!(
                    "  {} {:>cnt_w$} {:>dur_w$}",
                    Self::pad_cell("Playlist", name_col),
                    "Tracks",
                    "Duration",
                    cnt_w = count_col,
                    dur_w = dur_col
                )
            };
            let rule = "─".repeat(inner_w);
            let header_fg = if self.playlist_add_track_id.is_some() {
                self.theme_library_color()
            } else {
                self.theme_muted_color()
            };
            let p = Paragraph::new(vec![
                Line::from(Span::styled(
                    Self::truncate_text(&title_text, inner_w),
                    Style::default()
                        .fg(header_fg)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    rule,
                    Style::default().fg(self.theme_dim_color()).bg(bg),
                )),
            ])
            .style(Style::default().bg(bg));
            f.render_widget(p, hdr);
        }

        let viewport_height = list_area.height as usize;
        if viewport_height > 0 {
            self.last_library_page_size = viewport_height;
        }

        let total_rows = playlists.len() + 1; // + "+ New playlist"
        let (start, end) = Self::viewport_range_with_scroll(
            self.playlist_selected,
            &mut self.playlist_scroll_offset,
            total_rows,
            viewport_height,
        );

        let accent = self.theme_library_color();
        let title_fg = self.theme_title_color();
        let muted_fg = self.theme_muted_color();
        let active_playlist_id = app.active_playlist_id();

        let items: Vec<ListItem<'_>> = (start..end)
            .map(|row_idx| {
                let is_selected = row_idx == self.playlist_selected;
                let row_bg = if is_selected { accent } else { bg };
                let primary_fg = if is_selected { Color::Black } else { title_fg };
                let secondary_fg = if is_selected { Color::Black } else { muted_fg };

                if row_idx < playlists.len() {
                    let playlist = &playlists[row_idx];
                    let items = app.playlist_items(playlist.id);
                    let count = items.len();
                    let total_secs: i64 = items
                        .iter()
                        .filter_map(|item| item.track_id)
                        .filter_map(|id| app.track_by_id(id))
                        .filter_map(|t| t.duration_secs)
                        .sum();
                    let marker = if active_playlist_id == Some(playlist.id) {
                        "▶ "
                    } else {
                        "  "
                    };
                    let mut name_style = Style::default().fg(primary_fg).bg(row_bg);
                    if is_selected || active_playlist_id == Some(playlist.id) {
                        name_style = name_style.add_modifier(Modifier::BOLD);
                    }
                    let meta_style = Style::default().fg(secondary_fg).bg(row_bg);
                    let count_str = if count == 1 {
                        String::from("1 track")
                    } else {
                        format!("{count} tracks")
                    };
                    let dur_str = if total_secs > 0 {
                        Self::fmt_duration(total_secs)
                    } else {
                        String::from("--:--")
                    };

                    ListItem::new(Line::from(vec![
                        Span::styled(marker, name_style),
                        Span::styled(Self::pad_cell(&playlist.name, name_col), name_style),
                        Span::styled(
                            format!(" {:>cnt_w$}", count_str, cnt_w = count_col),
                            meta_style,
                        ),
                        Span::styled(format!(" {:>dur_w$}", dur_str, dur_w = dur_col), meta_style),
                    ]))
                    .style(Style::default().bg(row_bg))
                } else {
                    let mut style = Style::default()
                        .fg(if is_selected { Color::Black } else { accent })
                        .bg(row_bg);
                    if is_selected {
                        style = style.add_modifier(Modifier::BOLD);
                    }
                    ListItem::new(Line::from(Span::styled(
                        Self::pad_cell("  + New playlist", inner_w),
                        style,
                    )))
                    .style(Style::default().bg(row_bg))
                }
            })
            .collect();

        let mut list_state = ListState::default();
        list_state.select(Some(self.playlist_selected.saturating_sub(start)));
        f.render_stateful_widget(
            List::new(items).style(Style::default().bg(bg)),
            list_area,
            &mut list_state,
        );
    }

    fn draw_playlist_items_view(
        &mut self,
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        app: &App,
        playlists: &[crate::services::storage::Playlist],
    ) {
        let Some(playlist) = playlists.get(self.playlist_selected) else {
            self.playlist_modal_mode = PlaylistModalMode::BrowsePlaylists;
            return;
        };

        let items = app.playlist_items(playlist.id);
        let track_ids: Vec<i64> = items
            .iter()
            .map(|item| {
                if item.is_missing {
                    -1
                } else {
                    item.track_id.unwrap_or(-1)
                }
            })
            .collect();

        let mut selected = self.playlist_item_selected;
        let mut scroll_offset = self.playlist_item_scroll_offset;
        self.draw_track_table(
            f,
            area,
            app,
            &track_ids,
            &mut selected,
            &mut scroll_offset,
            true,
            "Playlist is empty. Press a on any track to add songs here.",
        );
        self.playlist_item_selected = selected;
        self.playlist_item_scroll_offset = scroll_offset;
    }

    pub(super) fn draw_playlist_prompt_popup(&self, f: &mut ratatui::Frame<'_>, app: &App) {
        let area = f.area();
        if area.width < 24 || area.height < 7 {
            return;
        }

        let popup_bg = self.theme_modal_bg_color();
        let popup_width = 52u16.min(area.width.saturating_sub(4));
        let popup_height = 5u16;
        let x = area.x + area.width.saturating_sub(popup_width) / 2;
        let y = area.y + area.height.saturating_sub(popup_height) / 2;
        let popup_area = Rect::new(x, y, popup_width, popup_height);

        let (title, body, border_color, bottom_hint) = match self.playlist_modal_mode {
            PlaylistModalMode::CreatePlaylist => {
                let formatted = crate::ui::input::text::format_with_cursor(
                    &self.playlist_rename_input,
                    self.playlist_input_cursor,
                );
                (
                    " New Playlist ",
                    format!(" Name: {}", formatted),
                    self.theme_popup_border_color(),
                    " [Enter] create  [Esc] cancel ",
                )
            }
            PlaylistModalMode::RenamePlaylist => {
                let formatted = crate::ui::input::text::format_with_cursor(
                    &self.playlist_rename_input,
                    self.playlist_input_cursor,
                );
                (
                    " Rename Playlist ",
                    format!(" Name: {}", formatted),
                    self.theme_popup_border_color(),
                    " [Enter] save  [Esc] cancel ",
                )
            }
            PlaylistModalMode::ConfirmDeletePlaylist => {
                let name = app
                    .playlists()
                    .get(self.playlist_selected)
                    .map(|p| p.name.as_str())
                    .unwrap_or("Playlist");
                (
                    " Delete Playlist ",
                    format!(" Delete \"{}\"?", name),
                    self.theme_modal_warning_color(),
                    " [Enter / x] confirm  [Esc] cancel ",
                )
            }
            PlaylistModalMode::BrowsePlaylists | PlaylistModalMode::BrowseItems => return,
        };

        let p = Paragraph::new(Line::from(Span::styled(
            body,
            Style::default().fg(self.theme_title_color()).bg(popup_bg),
        )))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .title_bottom(bottom_hint)
                .style(Style::default().bg(popup_bg))
                .border_style(Style::default().fg(border_color)),
        )
        .style(Style::default().bg(popup_bg));

        f.render_widget(Clear, popup_area);
        f.render_widget(p, popup_area);
    }
}
