use super::*;

pub(super) struct ModalSpec<'a> {
    pub width: u16,
    pub height: u16,
    pub title: &'a str,
    pub hint: &'a str,
    pub bg: Color,
    pub border: Color,
}

impl UiState {
    pub fn draw(&mut self, f: &mut ratatui::Frame<'_>, app: &App) {
        let area = f.area();
        if area.width < 12 || area.height < 6 {
            return;
        }

        if self.zen_mode {
            self.draw_zen_layout(f, area, app);
            if self.help_visible {
                self.draw_help_popup(f);
            }
            return;
        }

        let show_visualizer = self.visualizer_mode != VisualizerMode::Off && area.height >= 20;
        let dock_height = if area.height >= 12 { 3 } else { 2 };

        let mut constraints = vec![Constraint::Length(1), Constraint::Min(4)];
        if show_visualizer {
            constraints.push(Constraint::Length(7));
        }
        constraints.push(Constraint::Length(dock_height));
        constraints.push(Constraint::Length(1));

        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .split(area);

        self.draw_topbar(f, sections[0], app);
        self.draw_main_panel(f, sections[1], app);

        let mut next_idx = 2;
        if show_visualizer {
            self.draw_visualizer_panel(f, sections[next_idx], app);
            next_idx += 1;
        }

        self.draw_player_dock(f, sections[next_idx], app);
        self.draw_statusbar(f, sections[next_idx + 1]);

        if self.mode == InputMode::EditTag {
            self.draw_edit_tag_popup(f);
        }

        if self.active_tab == ActiveTab::Playlists
            && matches!(
                self.playlist_modal_mode,
                PlaylistModalMode::CreatePlaylist
                    | PlaylistModalMode::RenamePlaylist
                    | PlaylistModalMode::ConfirmDeletePlaylist
            )
        {
            self.draw_playlist_prompt_popup(f, app);
        }

        if self.help_visible {
            self.draw_help_popup(f);
        }
    }

    fn draw_zen_layout(&mut self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        let t = self.theme();
        let bg = t.panel_bg;
        let show_vis = self.visualizer_mode != VisualizerMode::Off && area.height >= 16;

        let mut constraints = vec![Constraint::Min(6)];
        if show_vis {
            constraints.push(Constraint::Length(8));
        }
        constraints.push(Constraint::Length(3));
        constraints.push(Constraint::Length(1));

        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .split(area);

        let hero_area = sections[0];
        let mut lines: Vec<Line<'static>> = Vec::new();
        let inner_h = hero_area.height as usize;

        let state_badge = if app.is_actively_playing() {
            "▶  NOW PLAYING"
        } else if app.current_track().is_some() {
            "⏸  PAUSED"
        } else {
            "■  NO TRACK"
        };

        let (title, artist, album) = match app.current_track() {
            Some(t) => (
                t.title.clone(),
                t.artist
                    .clone()
                    .unwrap_or_else(|| String::from("Unknown Artist")),
                t.album.clone().unwrap_or_default(),
            ),
            None => (
                String::from("Press z to browse library"),
                String::new(),
                String::new(),
            ),
        };

        let next_up = self.next_up_summary(app);
        let pos_ms = (app.playback_position_f32().max(0.0) * 1000.0).round() as i64;
        let lyric_window = {
            let track = app.current_track();
            self.refresh_lyrics_for_track(track).map(|lyrics| {
                let (prev, active, next) = lyrics.active_window(pos_ms);
                (
                    prev.map(ToOwned::to_owned),
                    active.map(ToOwned::to_owned),
                    next.map(ToOwned::to_owned),
                )
            })
        };
        let has_lyrics = lyric_window.is_some();
        let content_lines = 5
            + usize::from(!album.is_empty())
            + usize::from(has_lyrics) * 4
            + usize::from(next_up.is_some());
        let top_pad = inner_h.saturating_sub(content_lines) / 2;
        for _ in 0..top_pad {
            lines.push(Line::default());
        }

        let max_w = hero_area.width.saturating_sub(4) as usize;
        let styled_line = |text: String, color: Color, bold: bool| -> Line<'static> {
            let mut style = Style::default().fg(color).bg(bg);
            if bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            Line::from(Span::styled(text, style))
        };

        lines.push(styled_line(state_badge.to_string(), t.library, false));
        lines.push(Line::default());
        lines.push(styled_line(
            Self::truncate_text(&title, max_w),
            t.now_playing_row,
            true,
        ));
        if !artist.is_empty() {
            lines.push(styled_line(
                Self::truncate_text(&artist, max_w),
                t.title,
                false,
            ));
        }
        if !album.is_empty() {
            lines.push(styled_line(
                Self::truncate_text(&album, max_w),
                t.muted,
                false,
            ));
        }
        if let Some((prev_lyric, active_lyric, next_lyric)) = lyric_window {
            lines.push(Line::default());
            lines.push(styled_line(
                Self::truncate_text(prev_lyric.as_deref().unwrap_or(""), max_w),
                t.dim,
                false,
            ));
            lines.push(styled_line(
                Self::truncate_text(active_lyric.as_deref().unwrap_or("♪"), max_w),
                t.header,
                true,
            ));
            lines.push(styled_line(
                Self::truncate_text(next_lyric.as_deref().unwrap_or(""), max_w),
                t.muted,
                false,
            ));
        }
        if let Some(next) = next_up {
            lines.push(Line::default());
            lines.push(styled_line(
                Self::truncate_text(&next, max_w),
                t.muted,
                false,
            ));
        }

        let hero = Paragraph::new(lines)
            .style(Style::default().bg(bg))
            .alignment(Alignment::Center);
        f.render_widget(hero, hero_area);

        let mut next_idx = 1;
        if show_vis {
            self.draw_visualizer_panel(f, sections[next_idx], app);
            next_idx += 1;
        }
        self.draw_player_dock(f, sections[next_idx], app);
        self.draw_zen_statusbar(f, sections[next_idx + 1]);
    }

    fn next_up_summary(&self, app: &App) -> Option<String> {
        let queue = app.queue_ids();
        if queue.is_empty() {
            return None;
        }
        let current_id = app.playback_state().current_track_id;
        let next_id = if let Some(curr) = current_id {
            queue
                .iter()
                .position(|&id| id == curr)
                .and_then(|idx| queue.get(idx + 1).copied())
                .or_else(|| queue.first().copied())
        } else {
            queue.first().copied()
        }?;
        if Some(next_id) == current_id {
            return None;
        }
        let track = app.track_by_id(next_id)?;
        Some(format!(
            "Up Next: {} — {}",
            track.title,
            track.artist.as_deref().unwrap_or("Unknown Artist")
        ))
    }

    fn draw_zen_statusbar(&self, f: &mut ratatui::Frame<'_>, area: Rect) {
        let t = self.theme();
        let text = format!(
            " {} | z Exit Zen · Space Play · n/p Next/Prev · v Vis · S Sleep · ? Help ",
            self.status
        );
        let p = Paragraph::new(text).style(Style::default().fg(t.status).bg(t.panel_alt_bg));
        f.render_widget(p, area);
    }

    fn draw_main_panel(&mut self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        match self.active_tab {
            ActiveTab::Library | ActiveTab::Favorites => self.draw_tracks_tab(f, area, app),
            ActiveTab::Playlists => self.draw_playlists_tab(f, area, app),
            ActiveTab::Queue => self.draw_queue_tab(f, area, app),
        }
    }

    fn draw_topbar(&self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        let t = self.theme();
        let bg = t.panel_alt_bg;
        let accent = t.library;
        let header_fg = t.header;
        let muted = t.muted;

        let tabs = if area.width < 66 {
            [
                (ActiveTab::Library, "1 Lib"),
                (ActiveTab::Favorites, "2 Fav"),
                (ActiveTab::Playlists, "3 Pl"),
                (ActiveTab::Queue, "4 Que"),
            ]
        } else {
            [
                (ActiveTab::Library, "1 Library"),
                (ActiveTab::Favorites, "2 Favorites"),
                (ActiveTab::Playlists, "3 Playlists"),
                (ActiveTab::Queue, "4 Queue"),
            ]
        };
        let tab_gap = if area.width < 66 { " " } else { "  " };

        let mut right_spans: Vec<Span<'static>> = Vec::new();
        for (idx, (tab, label)) in tabs.iter().enumerate() {
            if idx > 0 {
                right_spans.push(Span::styled(tab_gap, Style::default().bg(bg)));
            }
            if *tab == self.active_tab {
                right_spans.push(Span::styled(
                    format!(" {} ", label),
                    Style::default()
                        .fg(Color::Black)
                        .bg(accent)
                        .add_modifier(Modifier::BOLD),
                ));
            } else {
                right_spans.push(Span::styled(
                    format!(" {} ", label),
                    Style::default().fg(muted).bg(bg),
                ));
            }
        }
        right_spans.push(Span::styled(" ", Style::default().bg(bg)));

        let left_text = if self.mode == InputMode::Search {
            let query =
                crate::ui::input::text::format_with_cursor(&self.search_input, self.search_cursor);
            format!(" melors · /{}", query)
        } else if let Some(playlist_name) = app.active_playlist_name() {
            format!(" melors · Playlist: {}", playlist_name)
        } else if self.sort_mode != SortMode::Artist {
            format!(
                " melors · {} tracks · Sort: {}",
                app.tracks().len(),
                self.sort_mode
            )
        } else {
            format!(" melors · {} tracks", app.tracks().len())
        };

        Self::draw_split_line(
            f,
            area,
            bg,
            &left_text,
            Style::default()
                .fg(header_fg)
                .bg(bg)
                .add_modifier(Modifier::BOLD),
            right_spans,
        );
    }

    pub(super) fn draw_split_line(
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        bg: Color,
        left_text: &str,
        left_style: Style,
        right_spans: Vec<Span<'static>>,
    ) {
        let right_width: usize = right_spans
            .iter()
            .map(|s| unicode_width::UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        let total_w = area.width as usize;
        let max_left = total_w.saturating_sub(right_width + 1);
        let left_fit = Self::truncate_text(left_text, max_left);
        let pad = total_w
            .saturating_sub(unicode_width::UnicodeWidthStr::width(left_fit.as_str()) + right_width);

        let mut spans = vec![
            Span::styled(left_fit, left_style),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
        ];
        spans.extend(right_spans);
        f.render_widget(
            Paragraph::new(Line::from(spans)).style(Style::default().bg(bg)),
            area,
        );
    }

    pub(super) fn draw_modal_popup(
        f: &mut ratatui::Frame<'_>,
        spec: ModalSpec<'_>,
        lines: Vec<Line<'_>>,
    ) {
        let area = f.area();
        let [row] = Layout::vertical([Constraint::Length(spec.height)])
            .flex(Flex::Center)
            .areas(area);
        let [popup_area] = Layout::horizontal([Constraint::Length(spec.width)])
            .flex(Flex::Center)
            .areas(row);

        let fitted_hint = Self::truncate_text(spec.hint, spec.width.saturating_sub(2) as usize);
        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(spec.title)
                    .title_bottom(fitted_hint)
                    .style(Style::default().bg(spec.bg))
                    .border_style(Style::default().fg(spec.border)),
            )
            .style(Style::default().bg(spec.bg));

        f.render_widget(Clear, popup_area);
        f.render_widget(paragraph, popup_area);
    }

    pub(super) fn truncate_text(text: &str, max_cols: usize) -> String {
        if max_cols == 0 {
            return String::new();
        }
        if unicode_width::UnicodeWidthStr::width(text) <= max_cols {
            return text.to_string();
        }
        if max_cols == 1 {
            return String::from("…");
        }
        let target = max_cols - 1;
        let mut width = 0usize;
        let mut out = String::new();
        for ch in text.chars() {
            let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            if cw == 0 && width == 0 {
                continue;
            }
            if width + cw > target {
                break;
            }
            out.push(ch);
            width += cw;
        }
        out.push('…');
        out
    }

    pub(super) fn pad_cell(text: &str, width: usize) -> String {
        if width == 0 {
            return String::new();
        }
        let fitted = Self::truncate_text(text, width);
        let used: usize = unicode_width::UnicodeWidthStr::width(fitted.as_str());
        if used < width {
            format!("{}{}", fitted, " ".repeat(width - used))
        } else {
            fitted
        }
    }
}
