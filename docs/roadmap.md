# Roadmap

## Shipped (v0.1 – v0.2)

- Local SQLite music index with incremental `mtime` scanning and debounced filesystem watcher
- Playback controls: play, pause, next, prev, seek, volume, mute, repeat, shuffle
- Fuzzy search (`artist:`, `album:`, `fav:`) and multi-playlist management
- Persistent session state (queue, position, theme, visualizer, active tab, playback preferences)

## Shipped (v1.0.0)

- Multi-format audio playback & real duration probing (`mp3`, `flac`, `ogg`, `wav`, `m4a`, `aac`) via `rodio` + `symphonia`
- Clean 4-tab retro TUI (`Library`, `Favorites`, `Playlists`, `Queue`) with Unicode display-width column alignment and smart `Album` column hiding
- Minimal bottom Player Dock, distraction-free Zen mode (`z`), one-hand visualizer/theme cycling (`v` / `T`)
- Real 512-point Hann-windowed FFT `Spectrum` visualizer + `Clock` + `CMatrix`
- Edit Tags modal (`t`) with optional `Artist - Title` filename rename toggle

## Shipped (v1.1.0)

- **Linux MPRIS2 D-Bus integration**: desktop media widget & hardware media key support (`playerctl`, DE panels) without altering TUI minimalism
- **Multi-format tag writing (`lofty`) & filename fallback**: edit and write tags cleanly across `mp3`, `flac`, `ogg`, `wav`, `m4a`; optional `parse_filename_metadata` auto-parses `Artist - Title` for tagless downloads
- **Library sort (`o`) & batch queue (`A`)**: cycle `Artist -> Title -> Plays -> Recent`, queue all visible/filtered tracks in one keystroke
- **Sleep timer (`S`)**: 15/30/45/60m countdown shown in Player Dock, automatically pauses and flushes playback state
- **Local synced lyrics (`.lrc`) in Zen mode**: displays 3-line real-time lyrics when a sibling `.lrc` file exists next to the playing track

## Future Ideas

- ReplayGain / loudness normalization
- Optional user-customizable keybindings in `config.toml`
- Playlist M3U/M3U8 import & export

## Non-Goals

- Cloud/streaming service integration
- Telemetry or usage analytics
- Heavy GUI mode
