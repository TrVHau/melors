use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;

use crate::core::model::TrackInput;

mod io;
mod validate;
mod watcher;

pub use watcher::{WatcherEventBatch, spawn_watcher_runtime};

#[derive(Debug, Default, Clone)]
pub struct ScanWarningAggregate {
    pub failed_files: usize,
    pub failed_paths_sample: Vec<String>,
}

#[derive(Debug)]
pub struct ScanResult {
    pub is_full_scan: bool,
    pub upserts: Vec<TrackInput>,
    pub seen_paths: HashSet<String>,
    pub removed_paths: Vec<String>,
    pub warnings: ScanWarningAggregate,
}

#[allow(dead_code)]
pub fn scan_music_dir(music_dir: &Path) -> Result<ScanResult> {
    scan_music_dir_with_known_mtimes(music_dir, &HashMap::new())
}

pub fn scan_music_dir_with_known_mtimes(
    music_dir: &Path,
    known_mtimes: &HashMap<String, i64>,
) -> Result<ScanResult> {
    if !validate::music_dir_is_scannable(music_dir) {
        return Ok(ScanResult {
            is_full_scan: true,
            upserts: Vec::new(),
            seen_paths: HashSet::new(),
            removed_paths: Vec::new(),
            warnings: ScanWarningAggregate::default(),
        });
    }

    io::scan_entries(music_dir, known_mtimes)
}

pub fn scan_dirty_paths(
    music_dir: &Path,
    dirty_paths: &HashSet<String>,
    known_mtimes: &HashMap<String, i64>,
) -> Result<ScanResult> {
    if !validate::music_dir_is_scannable(music_dir) {
        return Ok(ScanResult {
            is_full_scan: false,
            upserts: Vec::new(),
            seen_paths: HashSet::new(),
            removed_paths: Vec::new(),
            warnings: ScanWarningAggregate::default(),
        });
    }

    io::scan_dirty_entries(dirty_paths, known_mtimes)
}
