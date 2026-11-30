use super::*;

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
        let bg = self.theme_panel_bg_color();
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
        let content_lines = 5 + usize::from(!album.is_empty()) + usize::from(next_up.is_some());
        let top_pad = inner_h.saturating_sub(content_lines) / 2;
        for _ in 0..top_pad {
            lines.push(Line::default());
        }

        let max_w = hero_area.width.saturating_sub(4) as usize;
        lines.push(self.centered_line(hero_area.width, state_badge, self.theme_library_color()));
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            self.center_text(hero_area.width, &Self::truncate_text(&title, max_w)),
            Style::default()
                .fg(self.theme_now_playing_row_color())
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        )));
        if !artist.is_empty() {
            lines.push(self.centered_line(
                hero_area.width,
                &Self::truncate_text(&artist, max_w),
                self.theme_title_color(),
            ));
        }
        if !album.is_empty() {
            lines.push(self.centered_line(
                hero_area.width,
                &Self::truncate_text(&album, max_w),
                self.theme_muted_color(),
            ));
        }
        if let Some(next) = next_up {
            lines.push(Line::default());
            lines.push(self.centered_line(
                hero_area.width,
                &Self::truncate_text(&next, max_w),
                self.theme_muted_color(),
            ));
        }

        let hero = Paragraph::new(lines).style(Style::default().bg(bg));
        f.render_widget(hero, hero_area);

        let mut next_idx = 1;
        if show_vis {
            self.draw_visualizer_panel(f, sections[next_idx], app);
            next_idx += 1;
        }
        self.draw_player_dock(f, sections[next_idx], app);
        self.draw_zen_statusbar(f, sections[next_idx + 1]);
    }

    fn center_text(&self, width: u16, text: &str) -> String {
        let total = width as usize;
        let len = unicode_width::UnicodeWidthStr::width(text);
        let left_pad = total.saturating_sub(len) / 2;
        format!("{}{}", " ".repeat(left_pad), text)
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
        let text = format!(
            " {} | z Exit Zen · Space Play · n/p Next/Prev · v Visualizer · T Theme · ? Help ",
            self.status
        );
        let p = Paragraph::new(text).style(
            Style::default()
                .fg(self.theme_status_color())
                .bg(self.theme_panel_alt_bg_color()),
        );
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
        let bg = self.theme_panel_alt_bg_color();
        let accent = self.theme_library_color();
        let header_fg = self.theme_header_color();
        let muted = self.theme_muted_color();

        let tabs = [
            (ActiveTab::Library, "1 Library"),
            (ActiveTab::Favorites, "2 Favorites"),
            (ActiveTab::Playlists, "3 Playlists"),
            (ActiveTab::Queue, "4 Queue"),
        ];

        let mut right_spans: Vec<Span<'static>> = Vec::new();
        for (idx, (tab, label)) in tabs.iter().enumerate() {
            if idx > 0 {
                right_spans.push(Span::styled("  ", Style::default().bg(bg)));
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

        let right_width: usize = right_spans
            .iter()
            .map(|s| unicode_width::UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        let left_text = if self.mode == InputMode::Search {
            let query =
                crate::ui::input::text::format_with_cursor(&self.search_input, self.search_cursor);
            format!(" melors · /{}", query)
        } else if let Some(playlist_name) = app.active_playlist_name() {
            format!(" melors · Playlist: {}", playlist_name)
        } else {
            format!(" melors · {} tracks", app.tracks().len())
        };

        let total_w = area.width as usize;
        let max_left = total_w.saturating_sub(right_width + 1);
        let left_fit = Self::truncate_text(&left_text, max_left);
        let pad = total_w
            .saturating_sub(unicode_width::UnicodeWidthStr::width(left_fit.as_str()) + right_width);

        let mut spans = vec![
            Span::styled(
                left_fit,
                Style::default()
                    .fg(header_fg)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
        ];
        spans.extend(right_spans);

        let p = Paragraph::new(Line::from(spans)).style(Style::default().bg(bg));
        f.render_widget(p, area);
    }

    pub(super) fn truncate_text(text: &str, max_cols: usize) -> String {
        if max_cols == 0 {
            return String::new();
        }
        let mut width = 0usize;
        let mut out = String::new();
        let mut last_safe_len = 0usize;
        let mut last_safe_width = 0usize;
        for ch in text.chars() {
            let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            if width + cw > max_cols {
                // Need to truncate: replace last char with ellipsis if room
                if max_cols >= 1 {
                    let ellipsis_w = 1usize; // '…' is 1 column wide
                    // Wind back to where we can fit '…'
                    out.truncate(last_safe_len);
                    while last_safe_width + ellipsis_w > max_cols {
                        // back off one more char
                        let ch2 = out.pop();
                        if let Some(c) = ch2 {
                            last_safe_width = last_safe_width.saturating_sub(
                                unicode_width::UnicodeWidthChar::width(c).unwrap_or(0),
                            );
                        }
                    }
                    out.push('…');
                }
                return out;
            }
            out.push(ch);
            width += cw;
            if cw > 0 {
                last_safe_len = out.len();
                last_safe_width = width;
            }
        }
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
