use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedLyrics {
    pub lines: Vec<LyricLine>,
}

impl ParsedLyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Return `(prev_line, active_line, next_line)` at `position_ms`.
    pub fn active_window(&self, position_ms: i64) -> (Option<&str>, Option<&str>, Option<&str>) {
        if self.lines.is_empty() {
            return (None, None, None);
        }

        let next_idx = self
            .lines
            .partition_point(|line| line.time_ms <= position_ms);
        if next_idx == 0 {
            return (None, None, Some(self.lines[0].text.as_str()));
        }

        let active_idx = next_idx - 1;
        let prev = active_idx
            .checked_sub(1)
            .and_then(|idx| self.lines.get(idx))
            .map(|line| line.text.as_str());
        let active = self.lines.get(active_idx).map(|line| line.text.as_str());
        let next = self
            .lines
            .get(active_idx + 1)
            .map(|line| line.text.as_str());
        (prev, active, next)
    }
}

pub fn load_lrc_for_audio(audio_path: &Path) -> Option<ParsedLyrics> {
    let lrc_path = audio_path.with_extension("lrc");
    let raw = fs::read_to_string(lrc_path).ok()?;
    let parsed = parse_lrc(&raw);
    if parsed.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

/// Parse standard `.lrc` content (`[mm:ss]`, `[mm:ss.xx]`, `[mm:ss.xxx]`, multi-tags, `[offset:ms]`).
pub fn parse_lrc(content: &str) -> ParsedLyrics {
    let mut offset_ms = 0i64;
    let mut entries = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }

        if let Some(parsed_offset) = parse_offset_tag(line) {
            offset_ms = parsed_offset;
            continue;
        }

        let mut rest = line;
        let mut timestamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some((tag, remainder)) = after_open.split_once(']') else {
                break;
            };
            let Some(ts_ms) = parse_timestamp_ms(tag) else {
                break;
            };
            timestamps.push(ts_ms);
            rest = remainder;
        }

        if timestamps.is_empty() {
            continue;
        }

        let text = rest.trim().to_string();
        if text.is_empty() {
            continue;
        }

        for ts_ms in timestamps {
            entries.push(LyricLine {
                time_ms: (ts_ms - offset_ms).max(0),
                text: text.clone(),
            });
        }
    }

    entries.sort_by_key(|entry| entry.time_ms);
    ParsedLyrics { lines: entries }
}

fn parse_offset_tag(line: &str) -> Option<i64> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (key, value) = inner.split_once(':')?;
    if !key.trim().eq_ignore_ascii_case("offset") {
        return None;
    }
    value.trim().parse::<i64>().ok()
}

fn parse_timestamp_ms(tag: &str) -> Option<i64> {
    let (min_str, sec_part) = tag.trim().split_once(':')?;
    if min_str.is_empty() || !min_str.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let mins: i64 = min_str.parse().ok()?;

    let (sec_str, frac_ms) = if let Some((s, frac)) = sec_part.split_once('.') {
        (s, parse_fraction_ms(frac)?)
    } else if let Some((s, frac)) = sec_part.split_once(':') {
        (s, parse_fraction_ms(frac)?)
    } else {
        (sec_part, 0)
    };

    if sec_str.is_empty() || !sec_str.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let secs: i64 = sec_str.parse().ok()?;
    Some((mins * 60 + secs) * 1000 + frac_ms)
}

fn parse_fraction_ms(frac: &str) -> Option<i64> {
    if frac.is_empty() || !frac.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let trimmed = &frac[..frac.len().min(3)];
    let value: i64 = trimmed.parse().ok()?;
    Some(match trimmed.len() {
        1 => value * 100,
        2 => value * 10,
        _ => value,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lrc_handles_multi_timestamps_offset_and_window() {
        let sample = "\
[ti:Chuyen kenh]
[offset:500]
[00:05.50][00:20.00]Chorus line
[00:10.00]Verse one
[00:15.250]Verse two
";
        let lyrics = parse_lrc(sample);
        assert_eq!(lyrics.lines.len(), 4);
        assert_eq!(lyrics.lines[0].time_ms, 5000);
        assert_eq!(lyrics.lines[1].time_ms, 9500);
        assert_eq!(lyrics.lines[2].time_ms, 14750);
        assert_eq!(lyrics.lines[3].time_ms, 19500);

        assert_eq!(
            lyrics.active_window(1000),
            (None, None, Some("Chorus line"))
        );
        assert_eq!(
            lyrics.active_window(10_000),
            (Some("Chorus line"), Some("Verse one"), Some("Verse two"))
        );
        assert_eq!(
            lyrics.active_window(25_000),
            (Some("Verse two"), Some("Chorus line"), None)
        );
    }
}
