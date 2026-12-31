# Kyoku

A minimal desktop music player for your own music files, inspired by [foobar2000](https://www.foobar2000.org). Point it at a folder and it plays every song it finds there: `.mp3`, `.opus`, `.flac`, `.ogg`, `.wav`, `.m4a` and `.aac`.

Built with [Tauri 2](https://tauri.app) (Rust and plain HTML/CSS/JS).

## Features

- **Your music folder**: pick one folder and Kyoku scans it and all its subfolders. Each song shows title, artist, album, genre, track, year, time and cover. Songs without a cover show a gray vinyl placeholder.
- **Search and sort**: search by title, artist, album, genre or year, and click a column header to sort. The advanced search (the filter button in the search bar) combines a search field with up to three sort levels.
- **Playback**: seek, volume and mute, shuffle, repeat (all or one), a spectrum visualizer and a details panel with every tag of the song. The computer stays awake while a song plays. While nothing plays, the player panel can be hidden with its **X** button; playing a song shows it again.
- **Library views**: **View > Show library as** (Ctrl+1, Ctrl+2, Ctrl+3) chooses what the main window shows:
  - **Songs**: the list of all songs (default).
  - **Albums** and **Playlists**: cards with the cover of the first song, the number of songs and the total time. Click a card to see its songs (Esc or the mouse back button goes back, the mouse forward button opens it again), or press the play button on the card. A bar above the cards sorts them by name (A-Z), number of songs or total time, ascending or descending; playlists can also keep their own order. The sort is remembered.
  - Playing a song of an opened album or playlist (double click or Enter) replaces the queue with the songs after it, so it continues from that song. When the album or playlist ends, playback stops, and the Previous button walks back through the songs just played.
- **Columns**: the song list can be adjusted in two ways (the title always stays). **View > Show columns** switches the other columns on and off. The eye button in a column header (it appears when the pointer is on the header) collapses the column to a narrow strip, and the same button shows it again. The mobile layout has no collapsing.
- **Queue**: line up songs to play next. Queued songs play before the normal order.
- **Playlists**: create playlists from the right-click menu or from an advanced search, and play them in order or shuffled. In the Playlists window each playlist shows the cover of its first song, and playlists and songs can be dragged to change their order.
- **Metadata editor**: edit tags and the cover of a song without any other tool (all supported formats). It is off by default so songs are never changed by accident: switch it on with **Preferences > Enable metadata editing**, then use **File > Edit metadata** or right click a song > **Edit metadata**.
- **Background mode** (optional): with **Preferences > Enable tray**, closing the window keeps Kyoku in the system tray and opens a small always-on-top mini-player. Its open button brings the player window back; its close button (or Esc) exits the whole app.
- **Themes and layout**: six accent colors (**Preferences > Theme**) and a **Dark**, **Light** or **System default** mode (**Preferences > Mode**; dark is the default and System default follows Windows, also while the app runs). There are two layouts: a desktop one and a compact mobile one for windows 767 px wide or narrower.
- **Keyboard and mouse**: every button has a tooltip with its shortcut, and **Help > Keyboard shortcuts** (F1) lists all the keys. The mouse back and forward buttons move out of and back into an opened album or playlist.
- **Updates**: **Help > Check for updates** looks for a newer release on GitHub when you ask for it (Kyoku never connects by itself). **Help > About Kyoku** shows the version and the project link, which can be clicked or copied.

## Menus

- **File**: Change source (Ctrl+O), Reload player (Ctrl+R), Show settings file, Show playlists file, Edit metadata (Ctrl+E, only when metadata editing is on), Minimize window (Ctrl+M), Close window (Ctrl+W) and Exit (Ctrl+Q). Minimize and Close only work while the tray is enabled.
- **View**: Show library as, Show columns, Queue (Ctrl+Shift+Q) and Playlists (Ctrl+Shift+P).
- **Preferences**: Mode, Theme, Enable tray and Enable metadata editing.
- **Help**: Keyboard shortcuts (F1), Toggle developer tools (F12), About Kyoku and Check for updates. The Help menu is in every window that has a menu bar (player, Playlists, Queue, metadata editor, About and Keyboard shortcuts); those helper windows also have **File > Close window** (Ctrl+W).

The keys of the menus are handled by the menu and, as a safety net for systems where the web view keeps them, also by `src/js/menukeys.js` in every window. The app runs each key only once.

## Settings

Settings and playlists are stored in a folder called `Kyoku` (on Windows `%APPDATA%\Kyoku`: `settings.json` and `playlists.json`). **File > Show settings file** opens it. The keys of `settings.json`:

| Key                | Values                                                                       |
| ------------------ | ---------------------------------------------------------------------------- |
| `sourceDir`        | the music folder                                                             |
| `closeToTray`      | `true` when the tray is enabled                                              |
| `theme`            | the accent color                                                             |
| `mode`             | `dark` (default), `light` or `system`                                        |
| `libraryView`      | `songs` (default), `albums` or `playlists`                                   |
| `collapsedColumns` | columns collapsed with the eye button, for example `["genre", "year"]`       |
| `hiddenColumns`    | columns switched off in View > Show columns, for example `["album", "year"]` |
| `metadataEditing`  | `true` when metadata editing is on                                           |

The volume and the sort of the album and playlist cards are remembered by the web view itself.

## Play it

1. Download `kyoku.exe` from the [Releases](../../releases) page of this repository and run it.
2. Choose **File > Change source** and pick your music folder. Kyoku remembers it.

What you need:

- Windows 10 or 11. Kyoku is developed on Windows; other systems are untested (on Linux the system web view cannot play audio from the app's own protocol).
- The WebView2 runtime. It is already part of Windows 11, and the installer sets it up if it is missing.

Nothing else: no Node.js, no Rust, no ffmpeg.

## Build it

What you need:

- [Rust](https://rustup.rs) 1.82 or newer.
- On Windows, the _Microsoft C++ Build Tools_ ("Desktop development with C++"). See the [Tauri prerequisites](https://tauri.app/start/prerequisites/).
- [Node.js](https://nodejs.org) (any current version), only to run the Tauri command line tool.
- Optional: `ffmpeg` on the `PATH`, only for the tag tests that create sample songs.

The quickest way is one of the two scripts made for users. Each one installs the dependencies, tidies the files with Prettier and then runs or builds the app:

- `npm run user`: starts Kyoku straight from the source.
- `npm run user:app`: builds `src-tauri/target/release/kyoku.exe`, a single file you can copy anywhere.

The first build compiles the Rust dependencies and takes a few minutes; later ones are quick.

For development, `npm install` once and then `npm run dev` starts the app from source. The other commands:

- `npm run build:exe`: builds `src-tauri/target/release/kyoku.exe`, a single file you can copy anywhere.
- `npm run build`: the same plus an installer in `src-tauri/target/release/bundle/nsis/`.
- `npm test`: runs the Rust unit tests.
- `npm run format`: formats the pages, JSON and Markdown with Prettier.

## How it is made

- `src-tauri/`: the Rust side (library scan, tags, playlists, menus, tray, windows, settings).
- `src/`: the pages (player, queue, playlists, metadata editor, mini-player, About and Keyboard shortcuts). Plain HTML, CSS and ES modules with no front-end build step, so a changed page only needs `npm run dev` restarted.
- `src-tauri/src/update.rs`: the update check. The player page asks `api.github.com` for the latest release of the repository named in `REPO` (the only outside address allowed in `connect-src` in `tauri.conf.json`), and the app compares the tag with its own version.
- The version number lives in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`: change all three for a new release, and tag the release `vX.Y.Z`.
