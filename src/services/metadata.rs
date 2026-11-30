use std::fs::File;
use std::path::Path;

use id3::TagLike;
use symphonia::core::codecs::CODEC_TYPE_NULL;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey, Value};
use symphonia::core::probe::Hint;

#[derive(Debug, Clone)]
pub struct Metadata {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_secs: Option<i64>,
}

pub fn is_mp3_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"))
}

pub fn write_tag(
    path: &Path,
    title: &str,
    artist: Option<&str>,
    album: Option<&str>,
) -> anyhow::Result<()> {
    if !is_mp3_path(path) {
        anyhow::bail!("ID3 tag writing is only supported for MP3 files");
    }

    let mut tag = id3::Tag::read_from_path(path).unwrap_or_default();
    tag.set_title(title);
    match artist {
        Some(a) => tag.set_artist(a),
        None => tag.remove_artist(),
    }
    match album {
        Some(a) => tag.set_album(a),
        None => tag.remove_album(),
    }
    tag.write_to_path(path, id3::Version::Id3v24)?;
    Ok(())
}

pub fn read_metadata(path: &Path) -> Metadata {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Title")
        .to_string();

    let mut title = None;
    let mut artist = None;
    let mut album = None;
    let mut duration_secs = None;

    if is_mp3_path(path)
        && let Ok(tag) = id3::Tag::read_from_path(path)
    {
        title = tag.title().map(str::to_owned);
        artist = tag.artist().map(str::to_owned);
        album = tag.album().map(str::to_owned);
        duration_secs = tag.duration().map(i64::from).filter(|&d| d > 0);
    }

    let needs_probe = !is_mp3_path(path) || duration_secs.is_none() || title.is_none();
    if needs_probe && let Some(probed) = probe_symphonia_metadata(path) {
        if title.is_none() {
            title = probed.title;
        }
        if artist.is_none() {
            artist = probed.artist;
        }
        if album.is_none() {
            album = probed.album;
        }
        if duration_secs.is_none() {
            duration_secs = probed.duration_secs;
        }
    }

    Metadata {
        title: title.unwrap_or(fallback_title),
        artist,
        album,
        duration_secs,
    }
}

#[derive(Default)]
struct ProbedMetadata {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    duration_secs: Option<i64>,
}

fn probe_symphonia_metadata(path: &Path) -> Option<ProbedMetadata> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;

    let mut out = ProbedMetadata::default();
    if let Some(mut metadata) = probed.metadata.get()
        && let Some(rev) = metadata.skip_to_latest()
    {
        extract_tags_from_revision(rev, &mut out);
    }
    if let Some(rev) = probed.format.metadata().current() {
        extract_tags_from_revision(rev, &mut out);
    }

    if let Some(track) = probed
        .format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        && let Some((base, n_frames)) = track
            .codec_params
            .time_base
            .zip(track.codec_params.n_frames)
    {
        let time = base.calc_time(n_frames);
        let secs = time.seconds as i64 + i64::from(time.frac >= 0.5);
        if secs > 0 {
            out.duration_secs = Some(secs);
        }
    }

    Some(out)
}

/// Quickly probe just the duration from a file's container header.
/// Returns `None` if the format is unrecognised or the header lacks frame-count info.
pub fn probe_duration(path: &Path) -> Option<i64> {
    probe_symphonia_metadata(path)?.duration_secs
}

fn extract_tags_from_revision(rev: &MetadataRevision, out: &mut ProbedMetadata) {
    let mut album_artist = None;
    for tag in rev.tags() {
        let Value::String(value) = &tag.value else {
            continue;
        };
        let trimmed = value.trim();
        if trimmed.is_empty() {
            continue;
        }
        match tag.std_key {
            Some(StandardTagKey::TrackTitle) if out.title.is_none() => {
                out.title = Some(trimmed.to_string());
            }
            Some(StandardTagKey::Artist) if out.artist.is_none() => {
                out.artist = Some(trimmed.to_string());
            }
            Some(StandardTagKey::AlbumArtist) if album_artist.is_none() => {
                album_artist = Some(trimmed.to_string());
            }
            Some(StandardTagKey::Album) if out.album.is_none() => {
                out.album = Some(trimmed.to_string());
            }
            _ => {}
        }
    }
    if out.artist.is_none() {
        out.artist = album_artist;
    }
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

        let meta = read_metadata(&path);
        assert_eq!(meta.duration_secs, Some(2));
        assert!(meta.title.starts_with("melors-meta-test-"));

        let _ = fs::remove_file(path);
    }

    #[test]
    fn write_tag_rejects_non_mp3_files() {
        let path = Path::new("/tmp/sample.flac");
        let err = write_tag(path, "Title", None, None).expect_err("must reject non-mp3");
        assert!(err.to_string().contains("MP3"));
    }
}
