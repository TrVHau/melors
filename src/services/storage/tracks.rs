use super::*;
use rusqlite::params_from_iter;
use rusqlite::types::Value;

impl Storage {
    pub fn upsert_tracks(&mut self, inputs: &[TrackInput]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "
                INSERT INTO tracks (path, mtime, title, artist, album, duration)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(path) DO UPDATE SET
                    mtime=excluded.mtime,
                    title=CASE
                        WHEN tracks.title_override = 1 THEN tracks.title
                        ELSE excluded.title
                    END,
                    artist=CASE
                        WHEN tracks.artist_override = 1 THEN tracks.artist
                        ELSE excluded.artist
                    END,
                    album=CASE
                        WHEN tracks.album_override = 1 THEN tracks.album
                        ELSE excluded.album
                    END,
                    duration=excluded.duration
                WHERE
                    tracks.mtime IS NOT excluded.mtime
                    OR tracks.duration IS NOT excluded.duration
                    OR (tracks.title_override = 0 AND tracks.title IS NOT excluded.title)
                    OR (tracks.artist_override = 0 AND tracks.artist IS NOT excluded.artist)
                    OR (tracks.album_override = 0 AND tracks.album IS NOT excluded.album)
                ",
            )?;

            for t in inputs {
                stmt.execute(params![
                    t.path.to_string_lossy().to_string(),
                    t.mtime,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_secs,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn prune_missing_tracks(&mut self, seen_paths: &HashSet<String>) -> Result<usize> {
        let mut stale_ids = Vec::new();
        {
            let mut stmt = self.conn.prepare("SELECT id, path FROM tracks")?;
            let rows = stmt.query_map([], |row| {
                let id: i64 = row.get(0)?;
                let path: String = row.get(1)?;
                Ok((id, path))
            })?;

            for row in rows {
                let (id, path) = row?;
                if !seen_paths.contains(&path) {
                    stale_ids.push(id);
                }
            }
        }

        let tx = self.conn.transaction()?;
        delete_track_ids_tx(&tx, &stale_ids)?;
        tx.commit()?;

        Ok(stale_ids.len())
    }

    pub fn delete_tracks_by_paths(&mut self, paths: &[String]) -> Result<usize> {
        if paths.is_empty() {
            return Ok(0);
        }

        let mut stale_ids = Vec::new();
        {
            let mut stmt = self.conn.prepare("SELECT id FROM tracks WHERE path=?1")?;
            for path in paths {
                if let Some(id) = stmt
                    .query_row(params![path], |row| row.get::<_, i64>(0))
                    .optional()?
                {
                    stale_ids.push(id);
                }
            }
        }

        if stale_ids.is_empty() {
            return Ok(0);
        }

        let tx = self.conn.transaction()?;
        delete_track_ids_tx(&tx, &stale_ids)?;
        tx.commit()?;

        Ok(stale_ids.len())
    }

    pub fn load_tracks(&self) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare(
            "
            SELECT id, path, mtime, title, artist, album, duration, favorite, play_count
            FROM tracks
            ORDER BY artist COLLATE NOCASE ASC, album COLLATE NOCASE ASC, title COLLATE NOCASE ASC
            ",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Track {
                id: row.get(0)?,
                path: row.get::<_, String>(1)?.into(),
                mtime: row.get(2)?,
                title: row.get(3)?,
                artist: row.get(4)?,
                album: row.get(5)?,
                duration_secs: row.get(6)?,
                favorite: row.get::<_, i64>(7)? != 0,
                play_count: row.get(8)?,
            })
        })?;

        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(row?);
        }
        Ok(tracks)
    }

    pub fn load_track_mtimes(&self) -> Result<HashMap<String, i64>> {
        let mut stmt = self.conn.prepare("SELECT path, mtime FROM tracks")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;

        let mut out = HashMap::new();
        for row in rows {
            let (path, mtime) = row?;
            out.insert(path, mtime);
        }
        Ok(out)
    }

    #[allow(dead_code)]
    pub fn search_track_ids_with_filters(
        &self,
        artist: Option<&str>,
        album: Option<&str>,
        favorite: Option<bool>,
    ) -> Result<Vec<i64>> {
        let mut sql = String::from("SELECT id FROM tracks WHERE 1=1");
        let mut params = Vec::<Value>::new();

        if let Some(artist) = artist
            && !artist.trim().is_empty()
        {
            sql.push_str(" AND COALESCE(artist, '') LIKE ? COLLATE NOCASE");
            params.push(Value::from(format!("%{}%", artist.trim())));
        }

        if let Some(album) = album
            && !album.trim().is_empty()
        {
            sql.push_str(" AND COALESCE(album, '') LIKE ? COLLATE NOCASE");
            params.push(Value::from(format!("%{}%", album.trim())));
        }

        if let Some(favorite) = favorite {
            sql.push_str(" AND favorite = ?");
            params.push(Value::from(i64::from(favorite)));
        }

        sql.push_str(" ORDER BY artist COLLATE NOCASE ASC, album COLLATE NOCASE ASC, title COLLATE NOCASE ASC");

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(params), |row| row.get::<_, i64>(0))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn increment_play_count(&self, track_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played_at = CURRENT_TIMESTAMP WHERE id=?1",
            params![track_id],
        )?;
        Ok(())
    }

    pub fn update_track_duration(&self, track_id: i64, duration_secs: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET duration=?1 WHERE id=?2",
            params![duration_secs, track_id],
        )?;
        Ok(())
    }

    /// Return (id, path) for every track whose duration is still NULL in the DB.
    pub fn load_tracks_with_null_duration(&self) -> Result<Vec<(i64, std::path::PathBuf)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path FROM tracks WHERE duration IS NULL")?;
        let rows = stmt.query_map([], |row| {
            let id: i64 = row.get(0)?;
            let path: String = row.get(1)?;
            Ok((id, std::path::PathBuf::from(path)))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn toggle_favorite(&self, track_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET favorite = CASE favorite WHEN 0 THEN 1 ELSE 0 END WHERE id=?1",
            params![track_id],
        )?;
        Ok(())
    }

    pub fn rename_track(&self, track_id: i64, new_title: &str, new_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET title=?1, path=?2, title_override=1 WHERE id=?3",
            params![new_title, new_path, track_id],
        )?;
        Ok(())
    }

    pub fn rename_artist(&self, track_id: i64, new_artist: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET artist=?1, artist_override=1 WHERE id=?2",
            params![new_artist, track_id],
        )?;
        Ok(())
    }

    pub fn rename_album(&self, track_id: i64, new_album: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET album=?1, album_override=1 WHERE id=?2",
            params![new_album, track_id],
        )?;
        Ok(())
    }
}

fn delete_track_ids_tx(tx: &rusqlite::Transaction<'_>, stale_ids: &[i64]) -> Result<()> {
    for id in stale_ids {
        tx.execute("DELETE FROM queue_state WHERE track_id=?1", params![id])?;
        tx.execute(
            "UPDATE playback_state SET current_track_id=NULL, position_secs=0 WHERE current_track_id=?1",
            params![id],
        )?;
        tx.execute("DELETE FROM tracks WHERE id=?1", params![id])?;
        tx.execute(
            "UPDATE playlist_items SET track_id=NULL, is_missing=1 WHERE track_id=?1",
            params![id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db_path() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("melors-storage-test-{nanos}.sqlite"))
    }

    fn cleanup_db(path: &PathBuf) {
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(format!("{}-wal", path.to_string_lossy()));
        let _ = fs::remove_file(format!("{}-shm", path.to_string_lossy()));
    }

    #[test]
    fn upsert_preserves_album_when_album_override_enabled() {
        let db_path = temp_db_path();
        let mut storage = Storage::open(&db_path).expect("open storage");
        let track_path = PathBuf::from("/tmp/track-preserve.mp3");

        storage
            .upsert_tracks(&[TrackInput {
                path: track_path.clone(),
                mtime: 100,
                title: "Song".to_string(),
                artist: Some("Artist".to_string()),
                album: Some("Album A".to_string()),
                duration_secs: Some(180),
            }])
            .expect("initial upsert");

        let track_id = storage.load_tracks().expect("load tracks")[0].id;
        storage
            .rename_album(track_id, "Manual Album")
            .expect("rename album");

        storage
            .upsert_tracks(&[TrackInput {
                path: track_path,
                mtime: 100,
                title: "Song".to_string(),
                artist: Some("Artist".to_string()),
                album: Some("Scanned Album".to_string()),
                duration_secs: Some(180),
            }])
            .expect("second upsert");

        let tracks = storage.load_tracks().expect("load tracks after upsert");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].album.as_deref(), Some("Manual Album"));

        drop(storage);
        cleanup_db(&db_path);
    }

    #[test]
    fn upsert_updates_album_when_album_override_disabled() {
        let db_path = temp_db_path();
        let mut storage = Storage::open(&db_path).expect("open storage");
        let track_path = PathBuf::from("/tmp/track-update.mp3");

        storage
            .upsert_tracks(&[TrackInput {
                path: track_path.clone(),
                mtime: 100,
                title: "Song".to_string(),
                artist: Some("Artist".to_string()),
                album: Some("Album A".to_string()),
                duration_secs: Some(180),
            }])
            .expect("initial upsert");

        storage
            .upsert_tracks(&[TrackInput {
                path: track_path,
                mtime: 101,
                title: "Song".to_string(),
                artist: Some("Artist".to_string()),
                album: Some("Album B".to_string()),
                duration_secs: Some(180),
            }])
            .expect("second upsert");

        let tracks = storage.load_tracks().expect("load tracks after upsert");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].album.as_deref(), Some("Album B"));

        drop(storage);
        cleanup_db(&db_path);
    }

    #[test]
    fn search_track_ids_with_filters_supports_case_insensitive_partial_and_favorite() {
        let db_path = temp_db_path();
        let mut storage = Storage::open(&db_path).expect("open storage");

        storage
            .upsert_tracks(&[
                TrackInput {
                    path: PathBuf::from("/tmp/s1.mp3"),
                    mtime: 1,
                    title: "Song 1".to_string(),
                    artist: Some("Radiohead".to_string()),
                    album: Some("Kid A".to_string()),
                    duration_secs: Some(100),
                },
                TrackInput {
                    path: PathBuf::from("/tmp/s2.mp3"),
                    mtime: 1,
                    title: "Song 2".to_string(),
                    artist: Some("Massive Attack".to_string()),
                    album: Some("Mezzanine".to_string()),
                    duration_secs: Some(120),
                },
            ])
            .expect("seed tracks");

        let tracks = storage.load_tracks().expect("load tracks");
        let radiohead_id = tracks
            .iter()
            .find(|t| t.artist.as_deref() == Some("Radiohead"))
            .expect("radiohead track")
            .id;
        storage
            .toggle_favorite(radiohead_id)
            .expect("favorite track");

        let ids = storage
            .search_track_ids_with_filters(Some("radio"), Some("kid"), Some(true))
            .expect("search ids");
        assert_eq!(ids, vec![radiohead_id]);

        let mtimes = storage.load_track_mtimes().expect("load track mtimes");
        assert_eq!(mtimes.get("/tmp/s1.mp3").copied(), Some(1));
        assert_eq!(mtimes.get("/tmp/s2.mp3").copied(), Some(1));

        let removed = storage
            .delete_tracks_by_paths(&[String::from("/tmp/s2.mp3")])
            .expect("delete by path");
        assert_eq!(removed, 1);
        assert_eq!(storage.load_tracks().expect("remaining").len(), 1);

        drop(storage);
        cleanup_db(&db_path);
    }
}
