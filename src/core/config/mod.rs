use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

mod load;
mod paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub music_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub db_path: PathBuf,
    pub parse_filename_metadata: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(super) struct ConfigFile {
    pub(super) music_dir: Option<PathBuf>,
    #[serde(default)]
    pub(super) parse_filename_metadata: Option<bool>,
}

impl Config {
    pub fn load_or_create() -> Result<Self> {
        load::load_or_create()
    }
}
