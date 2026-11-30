use std::collections::HashMap;

use crate::core::model::{PlaybackState, Track};
use crate::services::storage::{Playlist, PlaylistItem};

pub struct AppSession {
    pub tracks: Vec<Track>,
    pub track_index_by_id: HashMap<i64, usize>,
    pub tracks_version: u64,
    pub queue: Vec<i64>,
    pub queue_version: u64,
    pub playlists: Vec<Playlist>,
    pub playlist_items_by_id: HashMap<i64, Vec<PlaylistItem>>,
    pub playlists_version: u64,
    pub active_playlist_id: Option<i64>,
    pub active_playlist_name: Option<String>,
    pub playback_state: PlaybackState,
}
