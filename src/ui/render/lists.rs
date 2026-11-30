use super::*;
use crate::core::model::Track;

struct ColumnWidths {
    title: usize,
    artist: usize,
    album: usize,
    time: usize,
}

impl UiState {
    fn compute_track_columns(inner_width: usize, has_album_data: bool) -> ColumnWidths {
        let prefix_and_gaps = 5usize; // 2-char marker (▶★) + 1 space + min gaps
        let time = 6usize;
        let avail = inner_width.saturating_sub(prefix_and_gaps + time);

        if inner_width >= 90 && has_album_data {
            let title = (avail * 42) / 100;
            let artist = (avail * 29) / 100;
            let album = avail.saturating_sub(title + artist);
            ColumnWidths {
                title: title.max(10),
                artist: artist.max(8),
                album: album.max(6),
                time,
            }
        } else if inner_width >= 56 {
            // No album column (or not enough data): give more space to title
            let title = (avail * 65) / 100;
            let artist = avail.saturating_sub(title);
            ColumnWidths {
                title: title.max(10),
                artist: artist.max(8),
                album: 0,
                time,
            }
        } else {
            ColumnWidths {
                title: avail.max(8),
                artist: 0,
                album: 0,
                time,
            }
        }
    }

    pub(super) fn draw_tracks_tab(&mut self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        self.refresh_library_cache(app);
        let ids = self.library_cached_track_ids.clone();
        let empty_msg = match (self.active_tab, self.mode) {
            (_, InputMode::Search) => "No matching tracks. Try another query or press Esc.",
            (ActiveTab::Favorites, _) => "No favorites yet. Press f on any track to star it.",
            _ => "Library is empty. Drop audio files in your music folder and press r.",
        };
        let mut selected = self.active_track_selection();
        let mut scroll_offset = match self.active_tab {
            ActiveTab::Favorites => self.favorites_scroll_offset,
            _ => self.library_scroll_offset,
        };

        self.draw_track_table(
            f,
            area,
            app,
            &ids,
            &mut selected,
            &mut scroll_offset,
            false,
            empty_msg,
        );

        self.set_active_track_selection(selected);
        match self.active_tab {
            ActiveTab::Favorites => self.favorites_scroll_offset = scroll_offset,
            _ => self.library_scroll_offset = scroll_offset,
        }
    }

    pub(super) fn draw_queue_tab(&mut self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        let ids = app.queue_ids().to_vec();
        let mut selected = self.queue_selected;
        let mut scroll_offset = self.queue_scroll_offset;

        self.draw_track_table(
            f,
            area,
            app,
            &ids,
            &mut selected,
            &mut scroll_offset,
            true,
            "Queue is empty. Press Enter or w on a track to queue it.",
        );

        self.queue_selected = selected;
        self.queue_scroll_offset = scroll_offset;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_track_table(
        &mut self,
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        app: &App,
        track_ids: &[i64],
        selected: &mut usize,
        scroll_offset: &mut usize,
        numbered: bool,
        empty_message: &str,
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

        let show_header = inner.height >= 6;
        let (header_area, list_area) = if show_header {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(2), Constraint::Min(1)])
                .split(inner);
            (Some(chunks[0]), chunks[1])
        } else {
            (None, inner)
        };

        let has_album_data = track_ids.iter().any(|&id| {
            app.track_by_id(id)
                .and_then(|t| t.album.as_deref())
                .is_some_and(|a| !a.is_empty())
        });
        let cols = Self::compute_track_columns(inner.width as usize, has_album_data);
        if let Some(hdr) = header_area {
            self.draw_track_table_header(f, hdr, &cols, numbered, bg);
        }

        let viewport_height = list_area.height as usize;
        if viewport_height > 0 {
            self.last_library_page_size = viewport_height;
        }

        if track_ids.is_empty() {
            *selected = 0;
            *scroll_offset = 0;
            let p = Paragraph::new(Line::from(Span::styled(
                format!(" {}", empty_message),
                Style::default().fg(self.theme_muted_color()).bg(bg),
            )))
            .style(Style::default().bg(bg));
            f.render_widget(p, list_area);
            return;
        }

        *selected = min(*selected, track_ids.len() - 1);
        let (start, end) = Self::viewport_range_with_scroll(
            *selected,
            scroll_offset,
            track_ids.len(),
            viewport_height,
        );

        let current_id = app.playback_state().current_track_id;
        let accent = self.theme_library_color();
        let title_fg = self.theme_title_color();
        let muted_fg = self.theme_muted_color();
        let playing_fg = self.theme_now_playing_row_color();
        let fav_fg = self.theme_favorite_color();

        let items: Vec<ListItem<'_>> = track_ids[start..end]
            .iter()
            .enumerate()
            .map(|(offset, &track_id)| {
                let global_idx = start + offset;
                let is_selected = global_idx == *selected;
                let is_playing = Some(track_id) == current_id;
                let track = app.track_by_id(track_id);
                self.build_track_list_item(
                    track,
                    global_idx,
                    numbered,
                    is_selected,
                    is_playing,
                    &cols,
                    bg,
                    accent,
                    title_fg,
                    muted_fg,
                    playing_fg,
                    fav_fg,
                )
            })
            .collect();

        let mut list_state = ListState::default();
        list_state.select(Some((*selected).saturating_sub(start)));

        let list = List::new(items).style(Style::default().bg(bg));
        f.render_stateful_widget(list, list_area, &mut list_state);
    }

    fn draw_track_table_header(
        &self,
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        cols: &ColumnWidths,
        numbered: bool,
        bg: Color,
    ) {
        let muted = self.theme_muted_color();
        let dim = self.theme_dim_color();
        // Header prefix must match the row prefix width exactly:
        //   numbered rows:   "▶01 " = 1 (play) + 2 (num) + 1 (space) = 4 display cols
        //   unnumbered rows: "▶★ " = 1 (play) + 1 (fav) + 1 (space)  = 3 display cols
        let prefix_hdr = if numbered { " #  " } else { "   " };

        let mut hdr_text = format!("{}{}", prefix_hdr, Self::pad_cell("Title", cols.title));
        if cols.artist > 0 {
            hdr_text.push(' ');
            hdr_text.push_str(&Self::pad_cell("Artist", cols.artist));
        }
        if cols.album > 0 {
            hdr_text.push(' ');
            hdr_text.push_str(&Self::pad_cell("Album", cols.album));
        }
        // Right-align "Time" into cols.time display columns
        let time_lbl = "Time";
        let time_pad = cols.time.saturating_sub(time_lbl.len());
        hdr_text.push(' ');
        hdr_text.push_str(&" ".repeat(time_pad));
        hdr_text.push_str(time_lbl);

        let rule = "─".repeat(area.width as usize);
        let p = Paragraph::new(vec![
            Line::from(Span::styled(
                hdr_text,
                Style::default()
                    .fg(muted)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(rule, Style::default().fg(dim).bg(bg))),
        ])
        .style(Style::default().bg(bg));
        f.render_widget(p, area);
    }

    #[allow(clippy::too_many_arguments)]
    fn build_track_list_item(
        &self,
        track: Option<&Track>,
        index: usize,
        numbered: bool,
        is_selected: bool,
        is_playing: bool,
        cols: &ColumnWidths,
        bg: Color,
        accent: Color,
        title_fg: Color,
        muted_fg: Color,
        playing_fg: Color,
        fav_fg: Color,
    ) -> ListItem<'static> {
        let row_bg = if is_selected { accent } else { bg };
        let primary_fg = if is_selected {
            Color::Black
        } else if is_playing {
            playing_fg
        } else {
            title_fg
        };
        let secondary_fg = if is_selected {
            Color::Black
        } else if is_playing {
            playing_fg
        } else {
            muted_fg
        };

        let (title, artist, album, duration, favorite) = match track {
            Some(t) => (
                t.title.as_str(),
                t.artist.as_deref().unwrap_or("Unknown Artist"),
                t.album.as_deref().unwrap_or(""),
                t.duration_secs
                    .map(Self::fmt_duration)
                    .unwrap_or_else(|| String::from("--:--")),
                t.favorite,
            ),
            None => ("[missing track]", "", "", String::from("--:--"), false),
        };

        let mut title_style = Style::default().fg(primary_fg).bg(row_bg);
        if is_selected || is_playing {
            title_style = title_style.add_modifier(Modifier::BOLD);
        }
        let meta_style = Style::default().fg(secondary_fg).bg(row_bg);
        let star_style = if is_selected {
            title_style
        } else {
            Style::default().fg(fav_fg).bg(row_bg)
        };

        let mut spans = if numbered {
            let play_mark = if is_playing { "▶" } else { " " };
            vec![Span::styled(
                format!("{}{:02} ", play_mark, (index + 1) % 100),
                title_style,
            )]
        } else {
            let play_mark = if is_playing { "▶" } else { " " };
            let fav_mark = if favorite { "★" } else { " " };
            vec![Span::styled(format!("{play_mark}{fav_mark} "), star_style)]
        };
        spans.push(Span::styled(Self::pad_cell(title, cols.title), title_style));

        if cols.artist > 0 {
            spans.push(Span::styled(" ", meta_style));
            spans.push(Span::styled(
                Self::pad_cell(artist, cols.artist),
                meta_style,
            ));
        }
        if cols.album > 0 {
            spans.push(Span::styled(" ", meta_style));
            spans.push(Span::styled(Self::pad_cell(album, cols.album), meta_style));
        }
        // Right-align duration using display width
        let dur_w = unicode_width::UnicodeWidthStr::width(duration.as_str());
        let dur_pad = cols.time.saturating_sub(dur_w);
        spans.push(Span::styled(
            format!(" {}{}", " ".repeat(dur_pad), duration),
            meta_style,
        ));

        ListItem::new(Line::from(spans)).style(Style::default().bg(row_bg))
    }
}

#[cfg(test)]
mod tests {
    use super::UiState;

    #[test]
    fn track_columns_adapt_to_terminal_width() {
        let wide = UiState::compute_track_columns(120, true);
        assert!(wide.artist > 0 && wide.album > 0);

        let wide_no_album = UiState::compute_track_columns(120, false);
        assert!(wide_no_album.artist > 0 && wide_no_album.album == 0);

        let medium = UiState::compute_track_columns(72, true);
        assert!(medium.artist > 0 && medium.album == 0);

        let narrow = UiState::compute_track_columns(44, true);
        assert!(narrow.artist == 0 && narrow.album == 0 && narrow.title >= 8);
    }
}
