use super::*;

impl UiState {
    pub fn draw(&mut self, f: &mut ratatui::Frame<'_>, app: &App) {
        let area = f.area();
        if area.width < 12 || area.height < 6 {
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

        let right_width: usize = right_spans.iter().map(|s| s.content.chars().count()).sum();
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
        let pad = total_w.saturating_sub(left_fit.chars().count() + right_width);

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

    pub(super) fn truncate_text(text: &str, max_chars: usize) -> String {
        if max_chars == 0 {
            return String::new();
        }
        let count = text.chars().count();
        if count <= max_chars {
            return text.to_string();
        }
        if max_chars == 1 {
            return String::from("…");
        }
        let mut out: String = text.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }

    pub(super) fn pad_cell(text: &str, width: usize) -> String {
        if width == 0 {
            return String::new();
        }
        let fitted = Self::truncate_text(text, width);
        let used = fitted.chars().count();
        if used < width {
            format!("{}{}", fitted, " ".repeat(width - used))
        } else {
            fitted
        }
    }
}
