use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::Result;
use walkdir::WalkDir;

use crate::core::model::TrackInput;
use crate::services::metadata;

use super::ScanResult;
use super::ScanWarningAggregate;
use super::validate;

pub(super) fn scan_entries(
    music_dir: &Path,
    known_mtimes: &HashMap<String, i64>,
    parse_filename_metadata: bool,
) -> Result<ScanResult> {
    let mut upserts = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut warnings = ScanWarningAggregate::default();

    for entry in WalkDir::new(music_dir)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if !entry.file_type().is_file() || !validate::is_supported_audio(path) {
            continue;
        }

        let canonical = canonicalize_or_original(path);
        let path_text = canonical.to_string_lossy().to_string();
        seen_paths.insert(path_text.clone());

        let mtime = match modified_unix_secs(&canonical) {
            Ok(mtime) => mtime,
            Err(err) => {
                record_warning(&mut warnings, &path_text, &err.to_string());
                continue;
            }
        };

        if known_mtimes.get(&path_text).copied() == Some(mtime) {
            continue;
        }

        upserts.push(build_track_input_with_mtime(
            canonical,
            mtime,
            parse_filename_metadata,
        ));
    }

    Ok(ScanResult {
        is_full_scan: true,
        upserts,
        seen_paths,
        removed_paths: Vec::new(),
        warnings,
    })
}

pub(super) fn scan_dirty_entries(
    dirty_paths: &HashSet<String>,
    known_mtimes: &HashMap<String, i64>,
    parse_filename_metadata: bool,
) -> Result<ScanResult> {
    let mut upserts = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut removed_paths = Vec::new();
    let mut warnings = ScanWarningAggregate::default();

    for dirty_path in dirty_paths {
        let path = PathBuf::from(dirty_path);
        match fs::metadata(&path) {
            Ok(meta) if meta.is_file() && validate::is_supported_audio(&path) => {
                let canonical = canonicalize_or_original(&path);
                let path_text = canonical.to_string_lossy().to_string();
                seen_paths.insert(path_text.clone());

                let mtime = match meta.modified() {
                    Ok(modified) => modified
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64,
                    Err(err) => {
                        record_warning(&mut warnings, &path_text, &err.to_string());
                        continue;
                    }
                };

                if known_mtimes.get(&path_text).copied() != Some(mtime) {
                    upserts.push(build_track_input_with_mtime(
                        canonical,
                        mtime,
                        parse_filename_metadata,
                    ));
                }
            }
            Ok(_) => {
                removed_paths.push(dirty_path.clone());
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {
                removed_paths.push(dirty_path.clone());
            }
            Err(err) => {
                record_warning(&mut warnings, dirty_path, &err.to_string());
            }
        }
    }

    Ok(ScanResult {
        is_full_scan: false,
        upserts,
        seen_paths,
        removed_paths,
        warnings,
    })
}

fn canonicalize_or_original(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn modified_unix_secs(path: &Path) -> Result<i64> {
    let metadata = fs::metadata(path)?;
    let mtime = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    Ok(mtime)
}

fn build_track_input_with_mtime(
    path: PathBuf,
    mtime: i64,
    parse_filename_metadata: bool,
) -> TrackInput {
    let tag = metadata::read_metadata(&path, parse_filename_metadata);
    TrackInput {
        path,
        mtime,
        title: tag.title,
        artist: tag.artist,
        album: tag.album,
        duration_secs: tag.duration_secs,
    }
}

#[cfg(test)]
fn build_track_input(path: PathBuf) -> std::result::Result<TrackInput, String> {
    let mtime = modified_unix_secs(&path).map_err(|e| e.to_string())?;
    Ok(build_track_input_with_mtime(path, mtime, true))
}

fn record_warning(warnings: &mut ScanWarningAggregate, path_text: &str, err: &str) {
    warnings.failed_files = warnings.failed_files.saturating_add(1);
    if warnings.failed_paths_sample.len() < 5 {
        warnings
            .failed_paths_sample
            .push(format!("{}: {}", path_text, err));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_track_input_returns_none_for_missing_file() {
        let missing = PathBuf::from("/tmp/melors-missing-file-for-scan-test.mp3");
        assert!(build_track_input(missing).is_err());
    }

    #[test]
    fn build_track_input_reads_minimal_mp3_like_file() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("melors-scan-test-{unique}.mp3"));
        std::fs::write(&path, b"not-a-real-mp3").expect("write temp file");

        let input = build_track_input(path.clone());
        assert!(input.is_ok());
        let input = input.expect("track input should exist");
        assert_eq!(input.path, path);
        assert!(!input.title.is_empty());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn warning_samples_are_bounded_but_count_keeps_growing() {
        let mut warnings = ScanWarningAggregate::default();
        for idx in 0..8 {
            record_warning(
                &mut warnings,
                &format!("/tmp/failure-{idx}.mp3"),
                "metadata read failed",
            );
        }
        assert_eq!(warnings.failed_files, 8);
        assert_eq!(warnings.failed_paths_sample.len(), 5);
    }

    #[test]
    fn scan_entries_skips_unchanged_mtime_and_keeps_seen_paths() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("melors-scan-mtime-test-{unique}"));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let track_path = dir.join("song.mp3");
        std::fs::write(&track_path, b"mp3-placeholder").expect("write temp file");

        let first = scan_entries(&dir, &HashMap::new(), true).expect("initial scan");
        assert_eq!(first.upserts.len(), 1);
        assert_eq!(first.seen_paths.len(), 1);

        let canonical_key = first.upserts[0].path.to_string_lossy().to_string();
        let mut known_mtimes = HashMap::new();
        known_mtimes.insert(canonical_key.clone(), first.upserts[0].mtime);

        let second = scan_entries(&dir, &known_mtimes, true).expect("incremental scan");
        assert!(second.upserts.is_empty());
        assert!(second.seen_paths.contains(&canonical_key));

        known_mtimes.insert(
            canonical_key.clone(),
            first.upserts[0].mtime.saturating_sub(1),
        );
        let third = scan_entries(&dir, &known_mtimes, true).expect("changed mtime scan");
        assert_eq!(third.upserts.len(), 1);

        let missing_path = dir.join("deleted.mp3").to_string_lossy().to_string();
        let mut dirty = HashSet::new();
        dirty.insert(canonical_key);
        dirty.insert(missing_path.clone());
        let dirty_res = scan_dirty_entries(&dirty, &known_mtimes, true).expect("dirty path scan");
        assert!(!dirty_res.is_full_scan);
        assert_eq!(dirty_res.upserts.len(), 1);
        assert_eq!(dirty_res.removed_paths, vec![missing_path]);

        let _ = std::fs::remove_dir_all(dir);
    }
}
