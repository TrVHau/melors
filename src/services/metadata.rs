use std::fs::File;
use std::path::Path;

use anyhow::Context;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, Tag};
use symphonia::core::codecs::CODEC_TYPE_NULL;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::{Hint, ProbeResult};

const TAG_WRITABLE_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "wav", "m4a"];

#[derive(Debug, Clone)]
pub struct Metadata {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_secs: Option<i64>,
}

pub fn supports_tag_writing(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            TAG_WRITABLE_EXTENSIONS
                .iter()
                .any(|allowed| ext.eq_ignore_ascii_case(allowed))
        })
}

pub fn write_tag(
    path: &Path,
    title: &str,
    artist: Option<&str>,
    album: Option<&str>,
) -> anyhow::Result<()> {
    if !supports_tag_writing(path) {
        anyhow::bail!("tag writing is only supported for mp3, flac, ogg, wav, and m4a files");
    }

    let mut tagged_file = Probe::open(path)?.read()?;
    let tag_type = tagged_file.primary_tag_type();
    if !tagged_file.tag_support(tag_type).is_writable() {
        anyhow::bail!("file container does not support writable tags");
    }

    if tagged_file.primary_tag_mut().is_none() {
        tagged_file.insert_tag(Tag::new(tag_type));
    }

    let tag = tagged_file
        .primary_tag_mut()
        .ok_or_else(|| anyhow::anyhow!("missing writable metadata tag"))?;
    tag.set_title(title.to_string());
    match artist.map(str::trim).filter(|s| !s.is_empty()) {
        Some(a) => tag.set_artist(a.to_string()),
        None => tag.remove_artist(),
    }
    match album.map(str::trim).filter(|s| !s.is_empty()) {
        Some(a) => tag.set_album(a.to_string()),
        None => tag.remove_album(),
    }

    tagged_file.save_to_path(path, WriteOptions::default())?;
    Ok(())
}

pub fn read_metadata(path: &Path, parse_filename_metadata: bool) -> Metadata {
    let fallback_stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Title")
        .to_string();

    let mut title = None;
    let mut artist = None;
    let mut album = None;
    let mut duration_secs = None;

    if let Ok(tagged_file) = Probe::open(path).and_then(|p| p.read()) {
        let secs = tagged_file.properties().duration().as_secs() as i64;
        if secs > 0 {
            duration_secs = Some(secs);
        }
        if let Some(tag) = tagged_file
            .primary_tag()
            .or_else(|| tagged_file.first_tag())
        {
            title = non_empty_owned(tag.title().as_deref());
            artist = non_empty_owned(tag.artist().as_deref());
            album = non_empty_owned(tag.album().as_deref());
        }
    }

    if duration_secs.is_none() {
        duration_secs = probe_symphonia_duration(path);
    }

    if title.is_none() && artist.is_none() && parse_filename_metadata {
        let (inferred_title, inferred_artist) = infer_metadata_from_filename_stem(&fallback_stem);
        title = Some(inferred_title);
        artist = inferred_artist;
    }

    Metadata {
        title: title.unwrap_or(fallback_stem),
        artist,
        album,
        duration_secs,
    }
}

/// Infer `(title, artist)` from tagless filenames such as `"006 - Indila - Dernière Danse (Clip Officiel)"`.
/// Leaves simple titles without `" - "` untouched.
pub fn infer_metadata_from_filename_stem(stem: &str) -> (String, Option<String>) {
    let cleaned = strip_video_noise_suffixes(stem);
    let mut parts: Vec<&str> = cleaned
        .split(" - ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();

    if parts.len() >= 3 && parts[0].len() <= 4 && parts[0].chars().all(|ch| ch.is_ascii_digit()) {
        parts.remove(0);
    }

    if parts.len() >= 2 {
        let artist = strip_outer_quotes(parts[0]).trim().to_string();
        let title_joined = parts[1..].join(" - ");
        let title = strip_outer_quotes(&title_joined).trim().to_string();
        if !artist.is_empty() && !title.is_empty() {
            return (title, Some(artist));
        }
    }

    let fallback = strip_outer_quotes(cleaned.trim()).trim().to_string();
    (
        if fallback.is_empty() {
            stem.to_string()
        } else {
            fallback
        },
        None,
    )
}

fn non_empty_owned(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn strip_video_noise_suffixes(raw: &str) -> String {
    const SUFFIXES: &[&str] = &[
        "(official music video)",
        "(official lyric video)",
        "(official video)",
        "[official music video]",
        "[official video]",
        "(clip officiel)",
        "(audio)",
        "[audio]",
        "official music video",
        "- music video",
    ];
    let mut current = raw.trim().to_string();
    loop {
        let lower = current.to_ascii_lowercase();
        let mut stripped = false;
        for suffix in SUFFIXES {
            if lower.ends_with(suffix) {
                let new_len = current.len().saturating_sub(suffix.len());
                current.truncate(new_len);
                current = current.trim().to_string();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    current
}

fn strip_outer_quotes(raw: &str) -> &str {
    let trimmed = raw.trim();
    for (open, close) in [('"', '"'), ('＂', '＂'), ('«', '»')] {
        if let Some(inner) = trimmed
            .strip_prefix(open)
            .and_then(|s| s.strip_suffix(close))
        {
            return inner.trim();
        }
    }
    trimmed
}

pub fn probe_symphonia_format(path: &Path) -> anyhow::Result<ProbeResult> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .context("failed to probe audio stream")
}

fn probe_symphonia_duration(path: &Path) -> Option<i64> {
    let probed = probe_symphonia_format(path).ok()?;

    let track = probed
        .format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)?;
    let (base, n_frames) = track
        .codec_params
        .time_base
        .zip(track.codec_params.n_frames)?;
    let time = base.calc_time(n_frames);
    let secs = time.seconds as i64 + i64::from(time.frac >= 0.5);
    (secs > 0).then_some(secs)
}

/// Quickly probe just the duration from a file's container header.
/// Returns `None` if the format is unrecognised or the header lacks frame-count info.
pub fn probe_duration(path: &Path) -> Option<i64> {
    if let Ok(tagged_file) = Probe::open(path).and_then(|p| p.read()) {
        let secs = tagged_file.properties().duration().as_secs() as i64;
        if secs > 0 {
            return Some(secs);
        }
    }
    probe_symphonia_duration(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn write_test_wav(path: &Path, sample_rate: u32, num_samples: u32) {
        let data_bytes = num_samples * 2; // mono 16-bit PCM
        let riff_size = 36 + data_bytes;
        let mut buf = Vec::with_capacity(44 + data_bytes as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
        buf.extend_from_slice(&1u16.to_le_bytes()); // mono
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_bytes.to_le_bytes());
        buf.resize(44 + data_bytes as usize, 0);
        fs::write(path, buf).expect("write wav fixture");
    }

    #[test]
    fn read_metadata_probes_real_duration_from_wav_header() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("melors-meta-test-{unique}.wav"));
        write_test_wav(&path, 8000, 16000); // 2 seconds

        let meta = read_metadata(&path, false);
        assert_eq!(meta.duration_secs, Some(2));
        assert!(meta.title.starts_with("melors-meta-test-"));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn write_tag_round_trips_wav_tags_with_lofty() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("melors-lofty-wav-{unique}.wav"));
        write_test_wav(&path, 8000, 8000);

        write_tag(&path, "Không Làm Gì", Some("Ngot"), Some("Ngọt"))
            .expect("wav tag write should succeed");

        let meta = read_metadata(&path, false);
        assert_eq!(meta.title, "Không Làm Gì");
        assert_eq!(meta.artist.as_deref(), Some("Ngot"));
        assert_eq!(meta.album.as_deref(), Some("Ngọt"));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn write_tag_rejects_unsupported_containers() {
        let path = Path::new("/tmp/sample.aac");
        let err = write_tag(path, "Title", None, None).expect_err("must reject raw .aac");
        assert!(err.to_string().contains("supported"));
    }

    #[test]
    fn filename_fallback_parses_numbered_artist_title_and_keeps_plain_names() {
        let (title, artist) =
            infer_metadata_from_filename_stem("006 - Indila - Dernière Danse (Clip Officiel)");
        assert_eq!(title, "Dernière Danse");
        assert_eq!(artist.as_deref(), Some("Indila"));

        let (title2, artist2) =
            infer_metadata_from_filename_stem("Александр Рыбак - ＂Небеса Европы＂");
        assert_eq!(title2, "Небеса Европы");
        assert_eq!(artist2.as_deref(), Some("Александр Рыбак"));

        let (plain_title, plain_artist) = infer_metadata_from_filename_stem("03 Hay Là");
        assert_eq!(plain_title, "03 Hay Là");
        assert_eq!(plain_artist, None);
    }
}
