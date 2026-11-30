use super::*;

impl Storage {
    pub fn save_playback_state(&self, state: &PlaybackState) -> Result<()> {
        self.conn.execute(
            "
            UPDATE playback_state
            SET current_track_id=?1,
                position_secs=?2,
                shuffle_enabled=?3,
                repeat_mode=?4,
                volume_percent=?5,
                muted=?6,
                theme=?7,
                visualizer_mode=?8,
                active_tab=?9,
                last_playlist_id=?10,
                sort_mode=?11,
                updated_at=CURRENT_TIMESTAMP
            WHERE id=1
            ",
            params![
                state.current_track_id,
                state.position_secs,
                i64::from(state.shuffle_enabled),
                state.repeat_mode.as_db_value(),
                i64::from(state.volume_percent.min(150)),
                i64::from(state.muted),
                state.theme,
                state.visualizer_mode,
                state.active_tab,
                state.last_playlist_id,
                state.sort_mode,
            ],
        )?;
        Ok(())
    }

    pub fn load_playback_state(&self) -> Result<PlaybackState> {
        let state = self
            .conn
            .query_row(
                "
                SELECT current_track_id,
                       position_secs,
                       shuffle_enabled,
                       repeat_mode,
                       volume_percent,
                       muted,
                       theme,
                       visualizer_mode,
                       active_tab,
                       last_playlist_id,
                       sort_mode
                FROM playback_state
                WHERE id=1
                ",
                [],
                |row| {
                    let volume = row.get::<_, i64>(4)?.clamp(0, 150) as u8;
                    Ok(PlaybackState {
                        current_track_id: row.get(0)?,
                        position_secs: row.get(1)?,
                        shuffle_enabled: row.get::<_, i64>(2)? != 0,
                        repeat_mode: RepeatMode::from_db_value(row.get::<_, i64>(3)?),
                        volume_percent: volume,
                        muted: row.get::<_, i64>(5)? != 0,
                        theme: row.get(6)?,
                        visualizer_mode: row.get(7)?,
                        active_tab: row.get(8)?,
                        last_playlist_id: row.get(9)?,
                        sort_mode: row.get(10)?,
                    })
                },
            )
            .optional()?;
        Ok(state.unwrap_or_default())
    }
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
        std::env::temp_dir().join(format!("melors-playback-state-test-{nanos}.sqlite"))
    }

    #[test]
    fn playback_state_persists_audio_and_ui_preferences() {
        let db_path = temp_db_path();
        let storage = Storage::open(&db_path).expect("open storage");

        let state = PlaybackState {
            current_track_id: None,
            position_secs: 42,
            shuffle_enabled: true,
            repeat_mode: RepeatMode::RepeatAll,
            volume_percent: 65,
            muted: true,
            theme: String::from("Ocean"),
            visualizer_mode: String::from("Clock"),
            active_tab: String::from("Favorites"),
            last_playlist_id: Some(7),
            sort_mode: String::from("Plays"),
        };

        storage.save_playback_state(&state).expect("save state");
        let loaded = storage.load_playback_state().expect("load state");
        assert_eq!(loaded, state);

        drop(storage);
        let _ = fs::remove_file(&db_path);
        let _ = fs::remove_file(format!("{}-wal", db_path.to_string_lossy()));
        let _ = fs::remove_file(format!("{}-shm", db_path.to_string_lossy()));
    }
}
