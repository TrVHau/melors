# UX Keymap (Single Source of Truth)

This file documents the keymap currently implemented in `src/ui/input/*`.

## Modes

- `Normal`: default browsing and playback control.
- `Search`: query input and filtered library navigation.
- `EditTag`: edit title/artist/album for the selected track.
- `PlaylistModal`: manage playlists and playlist items.

## Global (`all modes`)

- `Alt+0`: visualizer off (low-power)
- `Alt+1`: visualizer demo bars
- `Alt+2`: visualizer clock
- `Alt+3`: visualizer cmatrix
- `Alt+T`: cycle theme (`Neon -> Forest -> Ocean -> Rose -> Cyber -> Lava -> Aurora -> Candy -> Prism -> Scanline`)

## Normal Mode

### Navigation

- `q`: quit
- `Up` / `Down` or `k` / `j`: selection up/down
- `PageUp` / `PageDown` or `Ctrl+u` / `Ctrl+d`: page up/down
- `Home` / `End` or `g` / `G`: jump to top / bottom
- `c`: jump selection to currently playing track
- `?`: toggle keybindings help popup
- `Enter`: play selected track

### Playback

- `Space`: toggle play/pause
- `n`: next track
- `p`: previous track
- `Left` / `Right`: seek -5s / +5s
- `Shift+Left` / `Shift+Right`: seek -10s / +10s
- `[ / ]`: volume down/up
- `e`: cycle repeat mode
- `u`: toggle shuffle

### Library Actions

- `s`: enter search mode
- `l`: open playlist modal
- `r`: rescan library
- `f`: toggle favorite
- `a`: open playlist picker for selected/current track
- `t` or `T`: enter tag editor

## Search Mode

- `Esc`: back to normal mode
- `Enter`: play selected search result and exit search mode
- `Up` / `Down` or `Ctrl+p` / `Ctrl+n`, `PageUp` / `PageDown`: move in filtered results
- `Left` / `Right` / `Home` / `End` / `Ctrl+a` / `Ctrl+e`: move text cursor
- `Backspace` / `Delete` / `Ctrl+w` / `Ctrl+u`: delete character, word, or before cursor
- any printable char: insert at cursor (supports `artist:`, `album:`, `fav:` filters)

## EditTag Mode

- `Esc`: cancel
- `Tab` / `BackTab`: next / previous field (Title -> Artist -> Album)
- `Enter`: save
- `Left` / `Right` / `Home` / `End` / `Ctrl+a` / `Ctrl+e`: move text cursor
- `Backspace` / `Delete` / `Ctrl+w` / `Ctrl+u`: delete character, word, or before cursor
- any printable char: insert at cursor in active field

## Playlist Modal

Playlist mode uses a short control set:

- `Up` / `Down` or `k` / `j`: move selection
- `PageUp` / `PageDown` or `Ctrl+u` / `Ctrl+d`: page up/down
- `Home` / `End` or `g` / `G`: jump to top / bottom
- `?`: toggle keybindings help popup
- `Enter`: open selected playlist, play selected item, or start naming a new playlist from the `+ New playlist` row
- `a` (from Library/Normal mode): opens playlist picker to choose target playlist for the selected/current track
- `d`: remove selected item from the opened playlist
- `r`: rename selected playlist (from playlist list)
- `x`: open delete confirmation for selected playlist (from playlist list)
- `Esc`: go back from items to playlists, or close the playlist modal from playlist list

## Notes

- The old rename mode (`m`, `M`) is no longer active; metadata editing is done via `t`/`T` only.
- Playlist naming defaults to automatic (`Playlist 1`, `Playlist 2`, ...) and can be changed with `r`.
- Creating a playlist always asks for the name first; the default suggestion can be edited before pressing `Enter`.
- In playlist items view, modification is remove-only (`d`); adding is initiated from Library with `a`.
- Playlist deletion is available from playlist list with `x`, followed by explicit confirmation.
- Opening or playing a playlist makes that playlist become the current `Up Next` source.
- Status and header text are intentionally minimal; the UI no longer repeats full key hints on every screen.
