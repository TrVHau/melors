use super::*;
use crate::core::model::Track;

struct ColumnWidths {
    num_digits: usize,
    title: usize,
    artist: usize,
    album: usize,
    time: usize,
}

pub(super) struct TrackTableSpec<'a> {
    pub track_ids: &'a [i64],
    pub selected: &'a mut usize,
    pub scroll_offset: &'a mut usize,
    pub numbered: bool,
    pub empty_message: &'a str,
}

struct RowPalette {
    bg: Color,
    accent: Color,
    title_fg: Color,
    muted_fg: Color,
    playing_fg: Color,
    fav_fg: Color,
}

struct RowFlags {
    index: usize,
    numbered: bool,
    is_selected: bool,
    is_playing: bool,
}

impl UiState {
    fn track_prefix_dims(numbered: bool, row_count: usize) -> (usize, usize) {
        if numbered {
            let num_digits = row_count.max(10).ilog10() as usize + 1;
            (1 + num_digits + 1, num_digits)
        } else {
            (3, 0)
        }
    }

    fn compute_track_columns(
        inner_width: usize,
        numbered: bool,
        row_count: usize,
        has_album_data: bool,
    ) -> ColumnWidths {
        let (prefix, num_digits) = Self::track_prefix_dims(numbered, row_count);
        let time = 6usize;

        if inner_width >= 90 && has_album_data {
            let gaps = 3usize;
            let avail = inner_width.saturating_sub(prefix + gaps + time);
            let title = (avail * 42) / 100;
            let artist = (avail * 29) / 100;
            let album = avail.saturating_sub(title + artist);
            ColumnWidths {
                num_digits,
                title,
                artist,
                album,
                time,
            }
        } else if inner_width >= 56 {
            let gaps = 2usize;
            let avail = inner_width.saturating_sub(prefix + gaps + time);
            let title = (avail * 65) / 100;
            let artist = avail.saturating_sub(title);
            ColumnWidths {
                num_digits,
                title,
                artist,
                album: 0,
                time,
            }
        } else {
            let gaps = 1usize;
            let avail = inner_width.saturating_sub(prefix + gaps + time);
            ColumnWidths {
                num_digits,
                title: avail,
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
            TrackTableSpec {
                track_ids: &ids,
                selected: &mut selected,
                scroll_offset: &mut scroll_offset,
                numbered: false,
                empty_message: empty_msg,
            },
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
            TrackTableSpec {
                track_ids: &ids,
                selected: &mut selected,
                scroll_offset: &mut scroll_offset,
                numbered: true,
                empty_message: "Queue is empty. Press Enter or w on a track to queue it.",
            },
        );

        self.queue_selected = selected;
        self.queue_scroll_offset = scroll_offset;
    }

    pub(super) fn draw_track_table(
        &mut self,
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        app: &App,
        spec: TrackTableSpec<'_>,
    ) {
        let TrackTableSpec {
            track_ids,
            selected,
            scroll_offset,
            numbered,
            empty_message,
        } = spec;
        let t = self.theme();
        let bg = t.panel_bg;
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
        let cols = Self::compute_track_columns(
            inner.width as usize,
            numbered,
            track_ids.len(),
            has_album_data,
        );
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
                Style::default().fg(t.muted).bg(bg),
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
        let palette = RowPalette {
            bg,
            accent: t.library,
            title_fg: t.title,
            muted_fg: t.muted,
            playing_fg: t.now_playing_row,
            fav_fg: t.favorite,
        };

        let items: Vec<ListItem<'_>> = track_ids[start..end]
            .iter()
            .enumerate()
            .map(|(offset, &track_id)| {
                let global_idx = start + offset;
                let flags = RowFlags {
                    index: global_idx,
                    numbered,
                    is_selected: global_idx == *selected,
                    is_playing: Some(track_id) == current_id,
                };
                self.build_track_list_item(app.track_by_id(track_id), &flags, &cols, &palette)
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
        let t = self.theme();
        let muted = t.muted;
        let dim = t.dim;
        // Header prefix matches row prefix column count exactly:
        //   numbered rows:   " ▶01 " -> 1 + num_digits + 1 display cols
        //   unnumbered rows: "▶★ "  -> 3 display cols
        let prefix_hdr = if numbered {
            format!(" {:>w$} ", "#", w = cols.num_digits)
        } else {
            String::from("   ")
        };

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

    fn build_track_list_item(
        &self,
        track: Option<&Track>,
        flags: &RowFlags,
        cols: &ColumnWidths,
        palette: &RowPalette,
    ) -> ListItem<'static> {
        let RowFlags {
            index,
            numbered,
            is_selected,
            is_playing,
        } = *flags;
        let RowPalette {
            bg,
            accent,
            title_fg,
            muted_fg,
            playing_fg,
            fav_fg,
        } = *palette;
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
                format!(
                    "{}{:0width$} ",
                    play_mark,
                    index + 1,
                    width = cols.num_digits
                ),
                title_style,
            )]
        } else {
            let play_mark = if is_playing { "▶" } else { " " };
            let fav_mark = if favorite { "★" } else { " " };
            vec![
                Span::styled(play_mark, title_style),
                Span::styled(format!("{fav_mark} "), star_style),
            ]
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
    use super::{ColumnWidths, UiState};

    fn total_rendered_width(cols: &ColumnWidths, numbered: bool, count: usize) -> usize {
        let (prefix, _) = UiState::track_prefix_dims(numbered, count);
        let mut gaps = 1usize; // space before time
        if cols.artist > 0 {
            gaps += 1;
        }
        if cols.album > 0 {
            gaps += 1;
        }
        prefix + cols.title + cols.artist + cols.album + gaps + cols.time
    }

    #[test]
    fn track_columns_fit_exact_width_across_modes() {
        for width in [40, 48, 56, 72, 90, 120, 136] {
            for numbered in [false, true] {
                for count in [10, 113] {
                    for has_album in [false, true] {
                        let cols =
                            UiState::compute_track_columns(width, numbered, count, has_album);
                        assert_eq!(
                            total_rendered_width(&cols, numbered, count),
                            width,
                            "width mismatch for inner={width}, numbered={numbered}, count={count}, album={has_album}"
                        );
                    }
                }
            }
        }

        let wide = UiState::compute_track_columns(120, false, 10, true);
        assert!(wide.artist > 0 && wide.album > 0);

        let wide_no_album = UiState::compute_track_columns(120, false, 10, false);
        assert!(wide_no_album.artist > 0 && wide_no_album.album == 0);

        let medium = UiState::compute_track_columns(72, true, 10, true);
        assert!(medium.artist > 0 && medium.album == 0);

        let narrow = UiState::compute_track_columns(44, false, 10, true);
        assert!(narrow.artist == 0 && narrow.album == 0 && narrow.title >= 8);
    }
}
