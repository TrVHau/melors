use std::collections::{HashMap, HashSet};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::core::model::{PlaybackState, RepeatMode, Track, TrackInput};

mod migrations;
mod playback;
mod playlists;
mod queue;
mod tracks;
pub use playlists::{Playlist, PlaylistItem};

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn open(db_path: &std::path::Path) -> Result<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            ",
        )?;
        let storage = Self { conn };
        storage.run_migrations()?;
        Ok(storage)
    }
}
