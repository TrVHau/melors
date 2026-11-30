use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextEditResult {
    Modified,
    CursorMoved,
    NotHandled,
}

pub(super) fn clamp_cursor(text: &str, cursor: usize) -> usize {
    let mut idx = cursor.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub(super) fn prev_char_boundary(text: &str, cursor: usize) -> usize {
    let idx = clamp_cursor(text, cursor);
    if idx == 0 {
        return 0;
    }
    text[..idx]
        .char_indices()
        .next_back()
        .map(|(i, _)| i)
        .unwrap_or(0)
}

pub(super) fn next_char_boundary(text: &str, cursor: usize) -> usize {
    let idx = clamp_cursor(text, cursor);
    if idx >= text.len() {
        return text.len();
    }
    let ch_len = text[idx..].chars().next().map(char::len_utf8).unwrap_or(0);
    idx + ch_len
}

pub(crate) fn format_with_cursor(text: &str, cursor: usize) -> String {
    let idx = clamp_cursor(text, cursor);
    if idx == text.len() {
        format!("{text}_")
    } else {
        let (before, after) = text.split_at(idx);
        format!("{before}|{after}")
    }
}

pub(super) fn apply_text_edit_key(
    text: &mut String,
    cursor: &mut usize,
    key: KeyEvent,
) -> TextEditResult {
    *cursor = clamp_cursor(text, *cursor);
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);

    if alt {
        return TextEditResult::NotHandled;
    }

    match key.code {
        KeyCode::Left if !ctrl => {
            *cursor = prev_char_boundary(text, *cursor);
            TextEditResult::CursorMoved
        }
        KeyCode::Right if !ctrl => {
            *cursor = next_char_boundary(text, *cursor);
            TextEditResult::CursorMoved
        }
        KeyCode::Home => {
            *cursor = 0;
            TextEditResult::CursorMoved
        }
        KeyCode::End => {
            *cursor = text.len();
            TextEditResult::CursorMoved
        }
        KeyCode::Char('a') if ctrl => {
            *cursor = 0;
            TextEditResult::CursorMoved
        }
        KeyCode::Char('e') if ctrl => {
            *cursor = text.len();
            TextEditResult::CursorMoved
        }
        KeyCode::Char('u') if ctrl => {
            if *cursor == 0 {
                return TextEditResult::CursorMoved;
            }
            text.drain(..*cursor);
            *cursor = 0;
            TextEditResult::Modified
        }
        KeyCode::Char('w') if ctrl => {
            if *cursor == 0 {
                return TextEditResult::CursorMoved;
            }
            let mut start = *cursor;
            while start > 0 {
                let prev = prev_char_boundary(text, start);
                if text[prev..start].chars().all(char::is_whitespace) {
                    start = prev;
                } else {
                    break;
                }
            }
            while start > 0 {
                let prev = prev_char_boundary(text, start);
                if !text[prev..start].chars().all(char::is_whitespace) {
                    start = prev;
                } else {
                    break;
                }
            }
            text.drain(start..*cursor);
            *cursor = start;
            TextEditResult::Modified
        }
        KeyCode::Backspace => {
            if *cursor == 0 {
                return TextEditResult::CursorMoved;
            }
            let prev = prev_char_boundary(text, *cursor);
            text.drain(prev..*cursor);
            *cursor = prev;
            TextEditResult::Modified
        }
        KeyCode::Delete => {
            if *cursor >= text.len() {
                return TextEditResult::CursorMoved;
            }
            let next = next_char_boundary(text, *cursor);
            text.drain(*cursor..next);
            TextEditResult::Modified
        }
        KeyCode::Char(c) if !ctrl => {
            text.insert(*cursor, c);
            *cursor += c.len_utf8();
            TextEditResult::Modified
        }
        _ => TextEditResult::NotHandled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn cursor_supports_middle_insert_delete_and_word_erase() {
        let mut text = String::from("hello world");
        let mut cursor = text.len();

        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::Left, KeyModifiers::NONE)
            ),
            TextEditResult::CursorMoved
        );
        assert_eq!(cursor, text.len() - 1);

        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::Home, KeyModifiers::NONE)
            ),
            TextEditResult::CursorMoved
        );
        assert_eq!(cursor, 0);

        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::Char('X'), KeyModifiers::NONE)
            ),
            TextEditResult::Modified
        );
        assert_eq!(text, "Xhello world");
        assert_eq!(cursor, 1);

        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::Delete, KeyModifiers::NONE)
            ),
            TextEditResult::Modified
        );
        assert_eq!(text, "Xello world");

        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::End, KeyModifiers::NONE)
            ),
            TextEditResult::CursorMoved
        );
        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::Char('w'), KeyModifiers::CONTROL)
            ),
            TextEditResult::Modified
        );
        assert_eq!(text, "Xello ");

        assert_eq!(
            apply_text_edit_key(
                &mut text,
                &mut cursor,
                key(KeyCode::Char('u'), KeyModifiers::CONTROL)
            ),
            TextEditResult::Modified
        );
        assert_eq!(text, "");
        assert_eq!(cursor, 0);
    }

    #[test]
    fn cursor_handles_multibyte_utf8_cleanly() {
        let mut text = String::from("Nhạc");
        let mut cursor = text.len();
        apply_text_edit_key(
            &mut text,
            &mut cursor,
            key(KeyCode::Left, KeyModifiers::NONE),
        );
        apply_text_edit_key(
            &mut text,
            &mut cursor,
            key(KeyCode::Left, KeyModifiers::NONE),
        );
        assert_eq!(format_with_cursor(&text, cursor), "Nh|ạc");
        apply_text_edit_key(
            &mut text,
            &mut cursor,
            key(KeyCode::Backspace, KeyModifiers::NONE),
        );
        assert_eq!(text, "Nạc");
    }
}
