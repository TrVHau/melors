use super::*;

impl App {
    pub fn write_track_tags(
        &mut self,
        track_id: i64,
        title: &str,
        artist: &str,
        album: &str,
        rename_file: bool,
    ) -> Result<()> {
        let (old_path, new_path) = match self.track_by_id(track_id) {
            Some(t) => {
                let old_path = t.path.clone();
                let new_path = if rename_file {
                    let ext = old_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                    let safe_stem = build_filename_stem(title, artist);
                    let new_filename = if ext.is_empty() {
                        safe_stem
                    } else {
                        format!("{}.{}", safe_stem, ext)
                    };
                    old_path
                        .parent()
                        .unwrap_or(Path::new("."))
                        .join(&new_filename)
                } else {
                    old_path.clone()
                };
                (old_path, new_path)
            }
            None => return Ok(()),
        };

        if new_path != old_path {
            ensure_rename_target_available(&old_path, &new_path)?;
            std::fs::rename(&old_path, &new_path)?;
        }

        if crate::services::metadata::supports_tag_writing(&new_path)
            && let Err(err) = crate::services::metadata::write_tag(
                &new_path,
                title,
                if artist.is_empty() {
                    None
                } else {
                    Some(artist)
                },
                if album.is_empty() { None } else { Some(album) },
            )
        {
            if new_path != old_path {
                let _ = std::fs::rename(&new_path, &old_path);
            }
            return Err(err);
        }

        if self.session.playback_state.current_track_id == Some(track_id) && new_path != old_path {
            self.player.update_current_path(&old_path, &new_path);
        }

        self.storage
            .rename_track(track_id, title, &new_path.to_string_lossy())?;
        self.storage.rename_artist(track_id, artist)?;
        self.storage.rename_album(track_id, album)?;
        self.reload_session_state()
    }
}

fn ensure_rename_target_available(old_path: &Path, new_path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(new_path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
        Ok(new_meta) => {
            if is_same_file_path(old_path, new_path, &new_meta) {
                Ok(())
            } else {
                anyhow::bail!("target file already exists: {}", new_path.display())
            }
        }
    }
}

fn is_same_file_path(old_path: &Path, new_path: &Path, new_meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(old_meta) = std::fs::symlink_metadata(old_path) {
            return (old_meta.dev(), old_meta.ino()) == (new_meta.dev(), new_meta.ino());
        }
        let _ = new_path;
        false
    }
    #[cfg(not(unix))]
    {
        let _ = new_meta;
        old_path
            .to_string_lossy()
            .eq_ignore_ascii_case(&new_path.to_string_lossy())
    }
}

fn sanitize_filename_part(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        };
        out.push(mapped);
    }

    out.trim().trim_end_matches('.').to_string()
}

fn build_filename_stem(title: &str, artist: &str) -> String {
    let safe_title = sanitize_filename_part(title);
    let safe_artist = sanitize_filename_part(artist);

    let combined = if safe_artist.is_empty() {
        safe_title
    } else if safe_title.is_empty() {
        safe_artist
    } else {
        format!("{} - {}", safe_artist, safe_title)
    };

    let trimmed = combined.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        String::from("untitled")
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{build_filename_stem, ensure_rename_target_available, sanitize_filename_part};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sanitize_filename_part_replaces_invalid_chars() {
        let value = sanitize_filename_part("A/B:C*D?E\"F<G>H|I");
        assert_eq!(value, "A_B_C_D_E_F_G_H_I");
    }

    #[test]
    fn build_filename_stem_uses_artist_and_title() {
        let value = build_filename_stem("Song Name", "Artist Name");
        assert_eq!(value, "Artist Name - Song Name");
    }

    #[test]
    fn build_filename_stem_falls_back_when_empty() {
        let value = build_filename_stem("...   ", "");
        assert_eq!(value, "untitled");
    }

    #[test]
    fn ensure_rename_target_available_rejects_existing_different_file() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("melors-rename-test-{unique}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        let old_path = dir.join("old.mp3");
        let existing_path = dir.join("existing.mp3");
        let free_path = dir.join("free.mp3");
        fs::write(&old_path, b"old").expect("write old");
        fs::write(&existing_path, b"existing").expect("write existing");

        assert!(ensure_rename_target_available(&old_path, &free_path).is_ok());
        assert!(ensure_rename_target_available(&old_path, &old_path).is_ok());
        let err = ensure_rename_target_available(&old_path, &existing_path)
            .expect_err("must reject overwriting existing file");
        assert!(err.to_string().contains("already exists"));

        let _ = fs::remove_dir_all(dir);
    }
}
