# UX Keymap (Single Source of Truth)

This file documents the keymap currently implemented in `src/ui/input/*`.

## Tabs & Modes

- **Tabs**: `Library` (`1`), `Favorites` (`2`), `Playlists` (`3` / `l`), `Queue` (`4`), cycled via `Tab` / `Shift+Tab`.
- **Modes**: `Normal` (browsing & playback), `Search` (query input + live filtering), `EditTag` (metadata popup).

## Global (`all browsing tabs`)

- `z`: toggle Zen / Focus mode (`z` or `Esc` to exit; auto-loads sibling `.lrc` synced lyrics when present)
- `S`: cycle Sleep Timer (`Off -> 15m -> 30m -> 45m -> 60m -> Off`)
- `o`: cycle library sort (`Artist -> Title -> Plays -> Recent`)
- `v` or `Alt+0..3`: cycle or select visualizer (`Off` / `Spectrum` / `Clock` / `CMatrix`)
- `T` or `Alt+T`: cycle theme (`Neon -> Forest -> Ocean -> Rose -> Cyber -> Lava -> Aurora -> Candy -> Prism -> Scanline`)
- `?`: toggle keybindings help popup

## Normal Mode

### Tabs & Navigation

- `q`: quit
- `1`..`4`: switch to Library / Favorites / Playlists / Queue
- `Tab` / `Shift+Tab`: next / previous tab
- `Up` / `Down` or `k` / `j`: selection up/down
- `PageUp` / `PageDown` or `Ctrl+u` / `Ctrl+d`: page up/down
- `Home` / `End` or `g` / `G`: jump to top / bottom
- `c`: jump selection to currently playing track
- `Enter`: play selected track (sets active context queue on Library/Favorites)

### Playback

- `Space`: toggle play/pause
- `n`: next track
- `p`: restart current track (if > 3s elapsed) or previous track
- `Left` / `Right`: seek -5s / +5s
- `Shift+Left` / `Shift+Right`: seek -10s / +10s
- `[ / ]`: volume down/up
- `m`: toggle mute
- `e`: cycle repeat mode
- `u`: toggle shuffle

### Library, Queue & Tags

- `/` or `s`: enter search mode
- `l`: toggle Playlists tab
- `r` / `R`: rescan music folder (`R` also works inside Playlists tab)
- `f`: toggle favorite on selected track
- `a`: add selected/current track to a playlist (pre-selects last used playlist)
- `w` / `W` / `A`: add selected track to end of queue / queue to play next / queue all visible tracks
- `t`: enter tag editor (writes MP3/FLAC/OGG/WAV/M4A tags + optional file rename toggle on 4th field)

### Queue Tab

- `Enter`: play selected track in queue
- `d` / `Delete`: remove selected track from queue
- `K` / `J`: move selected track up / down in queue
- `C`: clear queue

## Search Mode

- `Esc`: exit search mode
- `Enter`: play selected search result (stays in search mode to audition more results)
- `Up` / `Down` or `Ctrl+p` / `Ctrl+n`, `PageUp` / `PageDown`: move in filtered results
- `Left` / `Right` / `Home` / `End` / `Ctrl+a` / `Ctrl+e`: move text cursor
- `Backspace` / `Delete` / `Ctrl+w` / `Ctrl+u`: delete character, word, or before cursor
- any printable char: insert at cursor (supports `artist:`, `album:`, `fav:` filters)

## EditTag Mode

- `Esc`: cancel
- `Tab` / `BackTab`: next / previous field (`Title -> Artist -> Album -> Rename file`)
- `Space` / `Left` / `Right` (on `Rename file` field): toggle whether saving renames the file on disk
- `Enter`: save
- `Left` / `Right` / `Home` / `End` / `Ctrl+a` / `Ctrl+e`: move text cursor (text fields)
- `Backspace` / `Delete` / `Ctrl+w` / `Ctrl+u`: delete character, word, or before cursor
- any printable char: insert at cursor in active text field

## Playlists Tab

- `Up` / `Down` or `k` / `j`: move selection
- `PageUp` / `PageDown` or `Ctrl+u` / `Ctrl+d`: page up/down
- `Home` / `End` or `g` / `G`: jump to top / bottom
- `Enter`: open selected playlist, play selected item, or create a new playlist from `+ New playlist`
- `d`: remove selected item from the opened playlist
- `r`: rename selected playlist (from playlist list)
- `x`: open delete confirmation for selected playlist (from playlist list)
- `Esc`: go back from items to playlists, or return to previous tab
