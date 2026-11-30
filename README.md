# melors

Keyboard-first terminal music player written in Rust.

## Highlights

- Local-only multi-format audio scanning (`mp3`, `flac`, `ogg`, `wav`, `m4a`, `aac`) with duration probing and optional `Artist - Title` filename fallback
- Fast keyboard workflow (no mouse) with 4 clean tabs (`Library`, `Favorites`, `Playlists`, `Queue`), sort cycling (`o`), and batch queueing (`A`)
- Minimal retro Player Dock with Sleep Timer (`S`) + distraction-free Zen mode (`z`) with local synced `.lrc` lyrics
- Linux MPRIS2 D-Bus media key & desktop bar controls (`playerctl`, DE widgets)
- Persistent playback state, queue, volume, mute, sort mode, theme, and active tab
- Theme presets + real FFT-driven audio spectrum visualizer (`v` / `Alt+0..3`)
- Multi-format in-TUI tag editing (`mp3`, `flac`, `ogg`, `wav`, `m4a`) with optional filename rename

## Quick Start

```bash
git clone https://github.com/TrVHau/melors
cd melors
cargo run --release
```

## Install

After the crate is published on crates.io:

```bash
cargo install melors
melors
```

Install directly from GitHub:

```bash
cargo install --git https://github.com/TrVHau/melors melors
melors
```

Linux build prerequisite (for audio backend):

```bash
sudo apt-get install -y pkg-config libasound2-dev
```

If your distro is not Debian/Ubuntu (for example Defora), install equivalent ALSA development packages using your system package manager.

## Runtime Paths

Created automatically on first run:

- Config: `~/.config/melors/config.toml`
- Database: `~/.local/share/melors/db.sqlite`
- Cache: `~/.cache/melors/`
- Default music dir: `~/Music/melors/`

Drop audio files (`.mp3`, `.flac`, `.ogg`, `.wav`, `.m4a`, `.aac`) in your music dir and press `r` to rescan anytime.

## Configuration

`~/.config/melors/config.toml`

```toml
music_dir = "/home/you/Music/melors"
parse_filename_metadata = true
```

## Keybindings

### App and Navigation

- `q`: quit
- `1`..`4` / `Tab` / `Shift+Tab`: switch between `Library`, `Favorites`, `Playlists`, `Queue`
- `Up` / `Down` or `k` / `j`: move selection
- `PageUp` / `PageDown` or `Ctrl+u` / `Ctrl+d`: page up/down
- `Home` / `End` or `g` / `G`: jump to top / bottom
- `c`: jump selection to currently playing track
- `z`: toggle Zen / Focus mode (shows local sibling `.lrc` synced lyrics when available)
- `S`: cycle Sleep Timer (`Off -> 15m -> 30m -> 45m -> 60m -> Off`)
- `o`: cycle sort mode (`Artist -> Title -> Plays -> Recent`)
- `?`: toggle keybindings help popup
- `Enter`: play selected track

### Playback

- `Space`: play/pause
- `n`: next track
- `p`: restart current track (if > 3s elapsed) or previous track
- `Left` / `Right`: seek -5s / +5s
- `Shift+Left` / `Shift+Right`: seek -10s / +10s
- `[` / `]`: volume down/up
- `m`: toggle mute

### Library & Queue

- `/` or `s`: search mode (supports `artist:`, `album:`, `fav:` filters and fuzzy search; `Enter` plays while keeping results open)
- `r` / `R`: rescan music directory
- `f`: toggle favorite on selected track
- `a`: open playlist picker to add selected (or currently playing) track
- `w` / `W` / `A`: add track to queue / queue next / queue all visible tracks
- In `Queue` tab: `d` / `Delete` remove, `J` / `K` move down/up, `C` clear queue

### Metadata Editing

- `t`: edit selected track metadata (title/artist/album), with an optional toggle to rename the file (`Artist - Title`, or `Title` when artist is empty).

Tag editor:

- `Tab` / `Shift+Tab`: next / previous field (`Title -> Artist -> Album -> File rename`)
- `Space`: toggle file rename (when focused on the 4th field)
- `Enter`: save
- `Esc`: cancel

### Playlist Quick Flow

1. Press `3` or `l` to open the `Playlists` tab.
2. Use `Up`/`Down` or `j`/`k` to choose a playlist or item.
3. Press `Enter` on a playlist to open it; press `Enter` on `+ New playlist` to name and create it.
4. Press `a` on any track to open the playlist picker (pre-selects the last used playlist) and `Enter` to add.
5. Press `d` in items view to remove the selected track from that playlist.
6. Press `r` in playlists view to rename the selected playlist, then `Enter` to save.
7. Press `x` in playlists view to open a delete confirmation, then `Enter` or `x` again to confirm.
8. Press `Esc` in items view to go back to playlists; press `Esc` again to return to your previous tab.
9. Press `Enter` in items view to play and set that playlist as the active `Queue`.

### Playback Modes and Visualizer

- `e`: cycle repeat (`Off -> One -> All`)
- `u`: toggle shuffle
- `v` or `Alt+0..3`: cycle or select visualizer (`Off`, `Spectrum`, `Clock`, `CMatrix`)
- `T` or `Alt+T`: cycle UI theme (`Neon -> Forest -> Ocean -> Rose -> Cyber -> Lava -> Aurora -> Candy -> Prism -> Scanline`)

## Project Structure

```text
src/
	app/
		actions/
			boot.rs
			playback.rs
			queue.rs
			library.rs
			rename.rs
			session.rs
		mod.rs
		state.rs
	core/
		config/
			mod.rs
			load.rs
			paths.rs
		model.rs
	features/
		lyrics.rs
		player/
			mod.rs
			control.rs
			analysis.rs
		search.rs
	services/
		scanner/
			mod.rs
			io.rs
			validate.rs
			watcher.rs
		storage/
			mod.rs
			migrations.rs
			tracks.rs
			playback.rs
			queue.rs
		metadata.rs
		mpris.rs
	ui/
		input/
			dispatch.rs
			normal.rs
			modes.rs
			selection.rs
		render/
			chrome.rs
			lists.rs
			playback.rs
			visualizer.rs
			theme.rs
		state/
			model.rs
			mode.rs
			cache.rs
```

## Development

```bash
cargo check
cargo run
cargo package
cargo publish --dry-run
```

## Notes

- Visualizer `Spectrum` (`v` / `Alt+1`) runs background FFT analysis over decoded audio frames via `symphonia`.
- Playlist items support play and remove; adding starts from any track view with `a`.

- `artifacts/release/checksums-<candidate-id>.txt`
- `artifacts/release/release-summary-<candidate-id>.md`
- `artifacts/release/approval-events.log`

Release gate inputs:

- `config/release-policy.toml`
- `config/docs-sync-checklist.md`
- Release notes reference path (`RELEASE_NOTES_PATH`, defaults to `docs/README.md`)

## License

MIT. See `LICENSE`.
