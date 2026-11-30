use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Library,
    Favorites,
    Playlists,
    Queue,
}

impl ActiveTab {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "favorites" => Self::Favorites,
            "playlists" => Self::Playlists,
            "queue" => Self::Queue,
            _ => Self::Library,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Library => Self::Favorites,
            Self::Favorites => Self::Playlists,
            Self::Playlists => Self::Queue,
            Self::Queue => Self::Library,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Library => Self::Queue,
            Self::Favorites => Self::Library,
            Self::Playlists => Self::Favorites,
            Self::Queue => Self::Playlists,
        }
    }
}

impl fmt::Display for ActiveTab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Library => write!(f, "Library"),
            Self::Favorites => write!(f, "Favorites"),
            Self::Playlists => write!(f, "Playlists"),
            Self::Queue => write!(f, "Queue"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
    EditTag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistModalMode {
    BrowsePlaylists,
    BrowseItems,
    CreatePlaylist,
    RenamePlaylist,
    ConfirmDeletePlaylist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualizerMode {
    Off,
    Cava,
    Clock,
    CMatrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTheme {
    Neon,
    Forest,
    Ocean,
    Rose,
    Cyber,
    Lava,
    Aurora,
    Candy,
    Prism,
    Scanline,
}

impl UiTheme {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "forest" => Self::Forest,
            "ocean" => Self::Ocean,
            "rose" => Self::Rose,
            "cyber" => Self::Cyber,
            "lava" => Self::Lava,
            "aurora" => Self::Aurora,
            "candy" => Self::Candy,
            "prism" => Self::Prism,
            "scanline" => Self::Scanline,
            _ => Self::Neon,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Neon => Self::Forest,
            Self::Forest => Self::Ocean,
            Self::Ocean => Self::Rose,
            Self::Rose => Self::Cyber,
            Self::Cyber => Self::Lava,
            Self::Lava => Self::Aurora,
            Self::Aurora => Self::Candy,
            Self::Candy => Self::Prism,
            Self::Prism => Self::Scanline,
            Self::Scanline => Self::Neon,
        }
    }
}

impl fmt::Display for UiTheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Neon => write!(f, "Neon"),
            Self::Forest => write!(f, "Forest"),
            Self::Ocean => write!(f, "Ocean"),
            Self::Rose => write!(f, "Rose"),
            Self::Cyber => write!(f, "Cyber"),
            Self::Lava => write!(f, "Lava"),
            Self::Aurora => write!(f, "Aurora"),
            Self::Candy => write!(f, "Candy"),
            Self::Prism => write!(f, "Prism"),
            Self::Scanline => write!(f, "Scanline"),
        }
    }
}

impl VisualizerMode {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "cava" | "demo bars" | "spectrum" => Self::Cava,
            "clock" => Self::Clock,
            "cmatrix" => Self::CMatrix,
            _ => Self::Off,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::Cava,
            Self::Cava => Self::Clock,
            Self::Clock => Self::CMatrix,
            Self::CMatrix => Self::Off,
        }
    }
}

impl fmt::Display for VisualizerMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off => write!(f, "Off"),
            Self::Cava => write!(f, "Cava"),
            Self::Clock => write!(f, "Clock"),
            Self::CMatrix => write!(f, "CMatrix"),
        }
    }
}

pub struct UiState {
    pub active_tab: ActiveTab,
    pub mode: InputMode,
    pub theme: UiTheme,
    pub visualizer_mode: VisualizerMode,
    pub visualizer_last_update_ms: u128,
    pub cava_cached_levels: Vec<(f32, f32)>,
    pub search_input: String,
    pub search_cursor: usize,
    pub edit_tag_track_id: Option<i64>,
    pub edit_tag_inputs: [String; 3],
    pub edit_tag_cursors: [usize; 3],
    pub edit_tag_rename_file: bool,
    pub edit_tag_field: usize,
    pub library_selected: usize,
    pub(crate) library_scroll_offset: usize,
    pub favorites_selected: usize,
    pub(crate) favorites_scroll_offset: usize,
    pub queue_selected: usize,
    pub(crate) queue_scroll_offset: usize,
    pub(crate) last_library_page_size: usize,
    pub zen_mode: bool,
    pub help_visible: bool,
    pub status: String,
    pub search_warning: Option<String>,
    pub sort_mode: SortMode,
    pub playlist_return_tab: ActiveTab,
    pub playlist_modal_mode: PlaylistModalMode,
    pub playlist_selected: usize,
    pub(crate) playlist_scroll_offset: usize,
    pub playlist_item_selected: usize,
    pub(crate) playlist_item_scroll_offset: usize,
    pub playlist_rename_input: String,
    pub playlist_input_cursor: usize,
    pub playlist_add_track_id: Option<i64>,
    pub playlist_action_latency_samples: u64,
    pub playlist_action_latency_total_micros: u128,
    pub playlist_action_latency_max_micros: u128,
    pub(super) library_cache_tracks_version: u64,
    pub(super) library_cache_query: String,
    pub(super) library_cache_mode: InputMode,
    pub(super) library_cache_tab: ActiveTab,
    pub(super) library_cache_sort_mode: SortMode,
    pub library_cached_track_ids: Vec<i64>,
    pub(super) seed_cache_valid: bool,
    pub(super) seed_cached_track_id: Option<i64>,
    pub(super) seed_cached_tracks_version: u64,
    pub(super) seed_cached_value: u64,
    pub(super) lyrics_cached_track_id: Option<i64>,
    pub(super) lyrics_cached_mtime: i64,
    pub(super) lyrics_cached: Option<crate::features::lyrics::ParsedLyrics>,
}

impl UiState {
    pub fn new() -> Self {
        Self::assert_keymap_compatibility();
        Self {
            active_tab: ActiveTab::Library,
            mode: InputMode::Normal,
            theme: UiTheme::Neon,
            visualizer_mode: VisualizerMode::Off,
            visualizer_last_update_ms: 0,
            cava_cached_levels: Vec::new(),
            search_input: String::new(),
            search_cursor: 0,
            edit_tag_track_id: None,
            edit_tag_inputs: [String::new(), String::new(), String::new()],
            edit_tag_cursors: [0, 0, 0],
            edit_tag_rename_file: true,
            edit_tag_field: 0,
            library_selected: 0,
            library_scroll_offset: 0,
            favorites_selected: 0,
            favorites_scroll_offset: 0,
            queue_selected: 0,
            queue_scroll_offset: 0,
            last_library_page_size: 10,
            zen_mode: false,
            help_visible: false,
            status: String::from("Ready"),
            search_warning: None,
            sort_mode: SortMode::Artist,
            playlist_return_tab: ActiveTab::Library,
            playlist_modal_mode: PlaylistModalMode::BrowsePlaylists,
            playlist_selected: 0,
            playlist_scroll_offset: 0,
            playlist_item_selected: 0,
            playlist_item_scroll_offset: 0,
            playlist_rename_input: String::new(),
            playlist_input_cursor: 0,
            playlist_add_track_id: None,
            playlist_action_latency_samples: 0,
            playlist_action_latency_total_micros: 0,
            playlist_action_latency_max_micros: 0,
            library_cache_tracks_version: 0,
            library_cache_query: String::new(),
            library_cache_mode: InputMode::Normal,
            library_cache_tab: ActiveTab::Library,
            library_cache_sort_mode: SortMode::Artist,
            library_cached_track_ids: Vec::new(),
            seed_cache_valid: false,
            seed_cached_track_id: None,
            seed_cached_tracks_version: 0,
            seed_cached_value: 0,
            lyrics_cached_track_id: None,
            lyrics_cached_mtime: 0,
            lyrics_cached: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ActiveTab;

    #[test]
    fn active_tab_cycles_and_parses() {
        assert_eq!(ActiveTab::from_name("favorites"), ActiveTab::Favorites);
        assert_eq!(ActiveTab::from_name("playlists"), ActiveTab::Playlists);
        assert_eq!(ActiveTab::from_name("queue"), ActiveTab::Queue);
        assert_eq!(ActiveTab::from_name("unknown"), ActiveTab::Library);

        assert_eq!(ActiveTab::Library.next(), ActiveTab::Favorites);
        assert_eq!(ActiveTab::Favorites.next(), ActiveTab::Playlists);
        assert_eq!(ActiveTab::Playlists.next(), ActiveTab::Queue);
        assert_eq!(ActiveTab::Queue.next(), ActiveTab::Library);
        assert_eq!(ActiveTab::Library.prev(), ActiveTab::Queue);
    }
}
