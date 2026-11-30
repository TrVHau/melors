use super::*;

const LIBRARY_STATUS_HINT: &str =
    "1-4 Tabs · / Search · Space Play · z Zen · v Vis · T Theme · ? Help";
const SEARCH_STATUS_HINT: &str = "Up/Down Move · Enter Play · Esc Close";
const PLAYLISTS_STATUS_HINT: &str = "Enter Open · r Rename · x Delete · a Add · ? Help · Esc Back";
const PLAYLIST_ITEMS_STATUS_HINT: &str = "Enter Play · d Remove · w Queue · ? Help · Esc Back";
const QUEUE_STATUS_HINT: &str = "Enter Play · d Remove · J/K Move · C Clear · ? Help";
const EDIT_TAG_STATUS_HINT: &str =
    "Tab/Shift+Tab Field · Space Toggle Rename · Enter Save · Esc Cancel";

impl UiState {
    fn statusbar_text(&self) -> String {
        match self.mode {
            InputMode::Normal => {
                let hint = match self.active_tab {
                    ActiveTab::Library | ActiveTab::Favorites => LIBRARY_STATUS_HINT,
                    ActiveTab::Queue => QUEUE_STATUS_HINT,
                    ActiveTab::Playlists => match self.playlist_modal_mode {
                        PlaylistModalMode::BrowseItems => PLAYLIST_ITEMS_STATUS_HINT,
                        _ => PLAYLISTS_STATUS_HINT,
                    },
                };
                format!(" {} | {} ", self.status, hint)
            }
            InputMode::Search => {
                let query = crate::ui::input::text::format_with_cursor(
                    &self.search_input,
                    self.search_cursor,
                );
                if let Some(warning) = &self.search_warning {
                    format!(" /{} | ! {} | {} ", query, warning, SEARCH_STATUS_HINT)
                } else {
                    format!(" /{} | {} ", query, SEARCH_STATUS_HINT)
                }
            }
            InputMode::EditTag => {
                if self.edit_tag_field == 3 {
                    let mode_label = if self.edit_tag_rename_file {
                        "[x] Rename file"
                    } else {
                        "[ ] Keep filename"
                    };
                    format!(" Edit [Rename]: {} | {} ", mode_label, EDIT_TAG_STATUS_HINT)
                } else {
                    let field_name = ["Title", "Artist", "Album"][self.edit_tag_field];
                    let value = crate::ui::input::text::format_with_cursor(
                        &self.edit_tag_inputs[self.edit_tag_field],
                        self.edit_tag_cursors[self.edit_tag_field],
                    );
                    format!(
                        " Edit [{}]: {} | {} ",
                        field_name, value, EDIT_TAG_STATUS_HINT
                    )
                }
            }
        }
    }

    pub(super) fn draw_player_dock(&self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App) {
        let panel_bg = self.theme_playback_panel_bg_color();
        let inner = if area.height >= 3 {
            let block = Block::default()
                .borders(Borders::TOP)
                .border_style(Style::default().fg(self.theme_dim_color()))
                .style(Style::default().bg(panel_bg));
            let inner = block.inner(area);
            f.render_widget(block, area);
            inner
        } else {
            area
        };

        if inner.width < 8 || inner.height == 0 {
            return;
        }

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(inner);

        self.draw_dock_top_line(f, rows[0], app, panel_bg);
        if rows.len() > 1 {
            self.draw_dock_progress_line(f, rows[1], app, panel_bg);
        }
    }

    fn draw_dock_top_line(&self, f: &mut ratatui::Frame<'_>, area: Rect, app: &App, bg: Color) {
        let icon = if app.is_actively_playing() {
            "▶"
        } else if app.current_track().is_some() {
            "⏸"
        } else {
            "■"
        };

        let left_text = if let Some(track) = app.current_track() {
            let artist = track.artist.as_deref().unwrap_or("Unknown Artist");
            match track.album.as_deref().filter(|a| !a.is_empty()) {
                Some(album) => format!(" {} {} — {} ({})", icon, track.title, artist, album),
                None => format!(" {} {} — {}", icon, track.title, artist),
            }
        } else {
            format!(" {} No track selected", icon)
        };

        let mut flags = Vec::new();
        if app.playback_state().repeat_mode != crate::core::model::RepeatMode::Off {
            flags.push(format!("Rep:{}", app.playback_state().repeat_mode));
        }
        if app.playback_state().shuffle_enabled {
            flags.push(String::from("Shuf"));
        }
        if app.is_muted() {
            flags.push(format!("Vol {}% [MUTE]", app.volume_percent()));
        } else {
            flags.push(format!("Vol {}%", app.volume_percent()));
        }
        let right_text = format!("{} ", flags.join(" · "));

        let total_w = area.width as usize;
        let right_w = unicode_width::UnicodeWidthStr::width(right_text.as_str());
        let max_left = total_w.saturating_sub(right_w + 1);
        let left_fit = Self::truncate_text(&left_text, max_left);
        let pad = total_w
            .saturating_sub(unicode_width::UnicodeWidthStr::width(left_fit.as_str()) + right_w);

        let title_color = if app.is_actively_playing() {
            self.theme_now_playing_row_color()
        } else {
            self.theme_title_color()
        };

        let line = Line::from(vec![
            Span::styled(
                left_fit,
                Style::default()
                    .fg(title_color)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
            Span::styled(
                right_text,
                Style::default().fg(self.theme_muted_color()).bg(bg),
            ),
        ]);
        f.render_widget(Paragraph::new(line).style(Style::default().bg(bg)), area);
    }

    fn draw_dock_progress_line(
        &self,
        f: &mut ratatui::Frame<'_>,
        area: Rect,
        app: &App,
        bg: Color,
    ) {
        let duration = app
            .current_track()
            .and_then(|track| track.duration_secs)
            .unwrap_or(0);
        let pos = app.playback_state().position_secs.max(0);
        let ratio = if duration > 0 {
            (pos as f64 / duration as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let time_label = if duration > 0 {
            format!(
                "  {} / {} ",
                Self::fmt_duration(pos),
                Self::fmt_duration(duration)
            )
        } else {
            format!("  {} / --:-- ", Self::fmt_duration(pos))
        };

        let total_w = area.width as usize;
        let time_w = unicode_width::UnicodeWidthStr::width(time_label.as_str());
        let bar_w = total_w.saturating_sub(time_w + 2);
        let filled = ((bar_w as f64) * ratio).round() as usize;
        let filled = filled.min(bar_w);
        let empty = bar_w.saturating_sub(filled);

        let line = Line::from(vec![
            Span::styled(" ", Style::default().bg(bg)),
            Span::styled(
                "━".repeat(filled),
                Style::default().fg(self.theme_progress_color()).bg(bg),
            ),
            Span::styled(
                "─".repeat(empty),
                Style::default().fg(self.theme_dim_color()).bg(bg),
            ),
            Span::styled(" ", Style::default().bg(bg)),
            Span::styled(
                time_label,
                Style::default().fg(self.theme_status_color()).bg(bg),
            ),
        ]);
        f.render_widget(Paragraph::new(line).style(Style::default().bg(bg)), area);
    }

    pub(super) fn draw_edit_tag_popup(&self, f: &mut ratatui::Frame<'_>) {
        let area = f.area();
        if area.width < 20 || area.height < 6 {
            return;
        }
        let popup_width = 68u16.min(area.width.saturating_sub(2));
        let popup_height = 6u16.min(area.height);
        let x = area.x + area.width.saturating_sub(popup_width) / 2;
        let y = area.y + area.height.saturating_sub(popup_height) / 2;
        let popup_area = Rect::new(x, y, popup_width, popup_height);
        let popup_bg = self.theme_modal_bg_color();
        let active_color = self.theme_popup_active_color();
        let inactive_color = self.theme_popup_inactive_color();
        let value_max_w = (popup_width as usize).saturating_sub(12).max(8);

        let field_names = ["Title ", "Artist", "Album "];
        let mut lines: Vec<Line<'_>> = (0..3)
            .map(|i| {
                let prefix = if self.edit_tag_field == i { "> " } else { "  " };
                let value_display = if self.edit_tag_field == i {
                    let full = crate::ui::input::text::format_with_cursor(
                        &self.edit_tag_inputs[i],
                        self.edit_tag_cursors[i],
                    );
                    Self::fit_input_around_cursor(
                        &full,
                        &self.edit_tag_inputs[i],
                        self.edit_tag_cursors[i],
                        value_max_w,
                    )
                } else {
                    Self::truncate_text(&self.edit_tag_inputs[i], value_max_w)
                };
                Line::from(vec![
                    Span::styled(
                        format!("{}{}: ", prefix, field_names[i]),
                        if self.edit_tag_field == i {
                            Style::default()
                                .fg(active_color)
                                .bg(popup_bg)
                                .add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(inactive_color).bg(popup_bg)
                        },
                    ),
                    Span::styled(
                        value_display,
                        Style::default().fg(self.theme_status_color()).bg(popup_bg),
                    ),
                ])
            })
            .collect();

        let rename_prefix = if self.edit_tag_field == 3 { "> " } else { "  " };
        let rename_label = if self.edit_tag_rename_file {
            "[x] Rename file to Artist - Title"
        } else {
            "[ ] Keep current filename"
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}File  : ", rename_prefix),
                if self.edit_tag_field == 3 {
                    Style::default()
                        .fg(active_color)
                        .bg(popup_bg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(inactive_color).bg(popup_bg)
                },
            ),
            Span::styled(
                Self::truncate_text(rename_label, value_max_w),
                Style::default().fg(self.theme_status_color()).bg(popup_bg),
            ),
        ]));

        let hint = Self::truncate_text(
            " [Tab] field · [Space] rename · [Enter] save · [Esc] cancel ",
            popup_width.saturating_sub(2) as usize,
        );

        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Edit Tags ")
                    .title_bottom(hint)
                    .style(Style::default().bg(popup_bg))
                    .border_style(Style::default().fg(self.theme_popup_border_color())),
            )
            .style(Style::default().bg(popup_bg));

        f.render_widget(Clear, popup_area);
        f.render_widget(paragraph, popup_area);
    }

    fn fit_input_around_cursor(
        formatted: &str,
        raw: &str,
        cursor: usize,
        max_cols: usize,
    ) -> String {
        if unicode_width::UnicodeWidthStr::width(formatted) <= max_cols {
            return formatted.to_string();
        }
        let byte_idx = cursor.min(raw.len());
        let cursor_col = unicode_width::UnicodeWidthStr::width(&raw[..byte_idx]);
        if cursor_col + 2 <= max_cols {
            return Self::truncate_text(formatted, max_cols);
        }
        // Scroll horizontally so the cursor stays near the right edge of the input window.
        let skip_cols = (cursor_col + 4).saturating_sub(max_cols);
        let mut skipped = 0usize;
        let mut start_byte = 0usize;
        for (idx, ch) in formatted.char_indices() {
            if skipped >= skip_cols {
                start_byte = idx;
                break;
            }
            skipped += unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            start_byte = idx + ch.len_utf8();
        }
        let sliced = &formatted[start_byte..];
        let body = Self::truncate_text(sliced, max_cols.saturating_sub(1));
        format!("…{body}")
    }

    pub(super) fn draw_help_popup(&self, f: &mut ratatui::Frame<'_>) {
        let area = f.area();
        if area.width < 20 || area.height < 8 {
            return;
        }

        let popup_bg = self.theme_modal_bg_color();
        let section_style = Style::default()
            .fg(self.theme_popup_active_color())
            .bg(popup_bg)
            .add_modifier(Modifier::BOLD);
        let text_style = Style::default().fg(self.theme_status_color()).bg(popup_bg);

        let lines = vec![
            Line::from(Span::styled("Tabs & Navigation", section_style)),
            Line::from(Span::styled(
                "  1..4 / Tab      Switch tabs (Library, Favorites, Playlists, Queue)",
                text_style,
            )),
            Line::from(Span::styled(
                "  Up/Down, j/k    Move selection    PgUp/PgDn, Ctrl+u/d  Page",
                text_style,
            )),
            Line::from(Span::styled(
                "  Home/End, g/G   Top / Bottom      c                    Current track",
                text_style,
            )),
            Line::from(Span::styled("Playback", section_style)),
            Line::from(Span::styled(
                "  Enter / Space   Play selected / Play-Pause",
                text_style,
            )),
            Line::from(Span::styled(
                "  n / p           Next / Restart (>3s) or Prev track",
                text_style,
            )),
            Line::from(Span::styled(
                "  Left / Right    Seek -5s / +5s    Shift+Left/Right     Seek -10s / +10s",
                text_style,
            )),
            Line::from(Span::styled(
                "  [ / ] / m       Volume down/up / Mute    e / u         Repeat / Shuffle",
                text_style,
            )),
            Line::from(Span::styled("Library, Queue & Playlists", section_style)),
            Line::from(Span::styled(
                "  / or s          Search (artist: album: fav:)    f      Favorite",
                text_style,
            )),
            Line::from(Span::styled(
                "  w / W           Add to queue / Play next        a      Add to playlist",
                text_style,
            )),
            Line::from(Span::styled(
                "  t / r           Edit tags / Rescan library",
                text_style,
            )),
            Line::from(Span::styled(
                "  Queue tab       d Remove · J/K Move down/up · C Clear",
                text_style,
            )),
            Line::from(Span::styled(
                "  Playlists tab   Enter Open · d Remove · r Rename · x Delete",
                text_style,
            )),
            Line::from(Span::styled("Appearance & Focus", section_style)),
            Line::from(Span::styled(
                "  z               Toggle Zen / Focus mode",
                text_style,
            )),
            Line::from(Span::styled(
                "  v / Alt+0..3    Cycle / Select Visualizer (Spectrum, Clock, CMatrix)",
                text_style,
            )),
            Line::from(Span::styled(
                "  T / Alt+T       Cycle theme    ? Help · q Quit",
                text_style,
            )),
        ];

        let popup_width = 76u16.min(area.width.saturating_sub(4));
        let popup_height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
        let x = area.x + area.width.saturating_sub(popup_width) / 2;
        let y = area.y + area.height.saturating_sub(popup_height) / 2;
        let popup_area = Rect::new(x, y, popup_width, popup_height);

        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Keybindings Help ")
                    .title_bottom(" [? / Esc / Enter] close ")
                    .style(Style::default().bg(popup_bg))
                    .border_style(Style::default().fg(self.theme_popup_border_color())),
            )
            .style(Style::default().bg(popup_bg));

        f.render_widget(Clear, popup_area);
        f.render_widget(paragraph, popup_area);
    }

    pub(super) fn draw_statusbar(&self, f: &mut ratatui::Frame<'_>, area: Rect) {
        let fg = if self.mode == InputMode::Search && self.search_warning.is_some() {
            self.theme_modal_warning_color()
        } else {
            self.theme_status_color()
        };
        let p = Paragraph::new(self.statusbar_text())
            .style(Style::default().fg(fg).bg(self.theme_panel_alt_bg_color()));
        f.render_widget(p, area);
    }

    pub(super) fn fmt_duration(secs: i64) -> String {
        let s = secs.max(0);
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
