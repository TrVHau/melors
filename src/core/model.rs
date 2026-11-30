use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Track {
    pub id: i64,
    pub path: PathBuf,
    pub mtime: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_secs: Option<i64>,
    pub favorite: bool,
    pub play_count: i64,
}

#[derive(Debug, Clone)]
pub struct TrackInput {
    pub path: PathBuf,
    pub mtime: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_secs: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    RepeatOne,
    RepeatAll,
}

impl RepeatMode {
    pub fn as_db_value(self) -> i64 {
        match self {
            Self::Off => 0,
            Self::RepeatOne => 1,
            Self::RepeatAll => 2,
        }
    }

    pub fn from_db_value(v: i64) -> Self {
        match v {
            1 => Self::RepeatOne,
            2 => Self::RepeatAll,
            _ => Self::Off,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::RepeatOne,
            Self::RepeatOne => Self::RepeatAll,
            Self::RepeatAll => Self::Off,
        }
    }
}

impl fmt::Display for RepeatMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off => write!(f, "Off"),
            Self::RepeatOne => write!(f, "One"),
            Self::RepeatAll => write!(f, "All"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Artist,
    Title,
    Plays,
    Recent,
}

impl SortMode {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "title" => Self::Title,
            "plays" | "mostplayed" => Self::Plays,
            "recent" | "newest" => Self::Recent,
            _ => Self::Artist,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Artist => Self::Title,
            Self::Title => Self::Plays,
            Self::Plays => Self::Recent,
            Self::Recent => Self::Artist,
        }
    }
}

impl fmt::Display for SortMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Artist => write!(f, "Artist"),
            Self::Title => write!(f, "Title"),
            Self::Plays => write!(f, "Plays"),
            Self::Recent => write!(f, "Recent"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackState {
    pub current_track_id: Option<i64>,
    pub position_secs: i64,
    pub shuffle_enabled: bool,
    pub repeat_mode: RepeatMode,
    pub volume_percent: u8,
    pub muted: bool,
    pub theme: String,
    pub visualizer_mode: String,
    pub active_tab: String,
    pub last_playlist_id: Option<i64>,
    pub sort_mode: String,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            current_track_id: None,
            position_secs: 0,
            shuffle_enabled: false,
            repeat_mode: RepeatMode::Off,
            volume_percent: 100,
            muted: false,
            theme: String::from("Neon"),
            visualizer_mode: String::from("Off"),
            active_tab: String::from("Library"),
            last_playlist_id: None,
            sort_mode: String::from("Artist"),
        }
    }
}
