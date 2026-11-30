use super::*;

impl Storage {
    pub(super) fn run_migrations(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS tracks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT NOT NULL UNIQUE,
                mtime INTEGER NOT NULL,
                title TEXT NOT NULL,
                artist TEXT,
                album TEXT,
                duration INTEGER,
                title_override INTEGER NOT NULL DEFAULT 0,
                artist_override INTEGER NOT NULL DEFAULT 0,
                favorite INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0,
                last_played_at TEXT
            );

            CREATE TABLE IF NOT EXISTS queue_state (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                position INTEGER NOT NULL,
                track_id INTEGER NOT NULL,
                FOREIGN KEY(track_id) REFERENCES tracks(id)
            );

            CREATE TABLE IF NOT EXISTS playback_state (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                current_track_id INTEGER,
                position_secs INTEGER NOT NULL DEFAULT 0,
                shuffle_enabled INTEGER NOT NULL DEFAULT 0,
                repeat_mode INTEGER NOT NULL DEFAULT 0,
                volume_percent INTEGER NOT NULL DEFAULT 100,
                muted INTEGER NOT NULL DEFAULT 0,
                theme TEXT NOT NULL DEFAULT 'Neon',
                visualizer_mode TEXT NOT NULL DEFAULT 'Off',
                active_tab TEXT NOT NULL DEFAULT 'Library',
                last_playlist_id INTEGER,
                sort_mode TEXT NOT NULL DEFAULT 'Artist',
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                FOREIGN KEY(current_track_id) REFERENCES tracks(id)
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            );

            CREATE TABLE IF NOT EXISTS playlist_items (
                playlist_id INTEGER NOT NULL,
                track_id INTEGER,
                original_path TEXT,
                is_missing INTEGER NOT NULL DEFAULT 0,
                order_index INTEGER NOT NULL,
                FOREIGN KEY(playlist_id) REFERENCES playlists(id),
                FOREIGN KEY(track_id) REFERENCES tracks(id)
            );

            CREATE INDEX IF NOT EXISTS idx_playlist_items_playlist_order
                ON playlist_items(playlist_id, order_index);
            CREATE INDEX IF NOT EXISTS idx_tracks_artist_nocase
                ON tracks(artist COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_tracks_album_nocase
                ON tracks(album COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_tracks_favorite
                ON tracks(favorite);
            ",
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO playback_state (id, current_track_id, position_secs, shuffle_enabled, repeat_mode) VALUES (1, NULL, 0, 0, 0)",
            [],
        )?;

        // Backfill override columns for older databases.
        let _ = self.conn.execute(
            "ALTER TABLE tracks ADD COLUMN title_override INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE tracks ADD COLUMN artist_override INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE tracks ADD COLUMN album_override INTEGER NOT NULL DEFAULT 0",
            [],
        );

        // Backfill audio and UI preference columns on playback_state for older databases.
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN volume_percent INTEGER NOT NULL DEFAULT 100",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN muted INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN theme TEXT NOT NULL DEFAULT 'Neon'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN visualizer_mode TEXT NOT NULL DEFAULT 'Off'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN active_tab TEXT NOT NULL DEFAULT 'Library'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN last_playlist_id INTEGER",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE playback_state ADD COLUMN sort_mode TEXT NOT NULL DEFAULT 'Artist'",
            [],
        );
        Ok(())
    }
}
