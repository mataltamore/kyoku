# Kyoku

A minimal, dark desktop music player for your own music files, inspired by [foobar2000](https://www.foobar2000.org). Point it at a folder and it plays every song it finds there: `.mp3`, `.opus`, `.flac`, `.ogg`, `.wav`, `.m4a` and `.aac`.

Built with [Tauri 2](https://tauri.app) (Rust and plain HTML/CSS/JS).

## Features

- **Your music folder**: pick one folder and Kyoku scans it and all its subfolders for `.mp3`, `.opus`, `.flac`, `.ogg`, `.wav`, `.m4a` and `.aac` files. Each song shows title, artist, album, genre, track, year, time and cover.
- **Search and sort**: search by title, artist, album, genre or year, and click a column header to sort. The advanced search combines a search field with up to three sort levels.
- **Playback**: seek, volume and mute, shuffle, repeat (all or one), a spectrum visualizer and a details panel with every tag of the song. The computer stays awake while a song plays.
- **Library view**: **View > Show library as** (Ctrl+1, Ctrl+2, Ctrl+3) chooses what the main window shows: **Songs** (the list, default), **Albums** or **Playlists**. The last two show cards with the cover of the first song of each album or playlist; click a card to see its songs (Esc or the mouse back button goes back, the mouse forward button opens it again), or press the play button on it. Playing a song of an opened album or playlist (double click or Enter) replaces the queue with the songs after it, so the album or playlist continues from that song (the Playlists window does the same). When an album or playlist ends, playback stops. Albums and playlists can be sorted (bar above the cards): by name (A-Z), number of songs or total time, ascending or descending; playlists also keep their own order. The sort is remembered. The choice is saved as `libraryView` (`songs`, `albums` or `playlists`) in `settings.json`.
- **Collapsible columns**: every column header of the song list, except the title, has a small eye button (it appears when the pointer is on the header) that hides the column in a narrow strip; the button in the strip (or a click on it) shows the column again. The mobile layout has no collapsing. The choice is saved as `collapsedColumns` (for example `["genre", "year"]`) in `settings.json`.
- **Show columns**: **View > Show columns** switches the columns of the song list (all but the title) on and off. The hidden ones are saved as `hiddenColumns` (for example `["album", "year"]`) in `settings.json`.
- **Keyboard shortcuts**: the keys of the menus (Ctrl+O, Ctrl+1/2/3, F1...) are handled by the menu and, as a safety net for systems where the web view keeps them, also by `menukeys.js` in every window; the app runs each only once. The full list is in **Help > Keyboard shortcuts**.
- **Queue**: line up songs to play next. Queued songs play before the normal order.
- **Playlists**: create playlists from the right-click menu or from an advanced search, and play them in order or shuffled. In the playlist window, drag a playlist in the left list, or a song inside a playlist, with the mouse to change its order.
- **Metadata editor**: edit tags and the cover of a song without any other tool (all supported formats). Hidden by default so songs are never changed by accident: switch it on with **Preferences > Enable metadata editing**, then use **File > Edit metadata** or right click a song > **Edit metadata**.
- **Background mode** (optional): closing the window keeps Kyoku in the system tray and opens a small always-on-top mini-player. Its open button brings the player window back; its close button (or Esc) exits the whole app.
- **Themes and layout**: six accent colors, a **dark mode** (the default), a **light mode** or **System default** (follows Windows, also while the app runs) from **Preferences > Mode** (and the accent color from **Preferences > Theme**), and a layout that adapts to the window size.
- **Updates**: **Help > Check for updates** looks for a newer release on GitHub when you ask for it (Kyoku never connects by itself). **Help > About Kyoku** shows the version (1.1.0) and the project link, which can be clicked or copied.
- **Keyboard shortcuts**: every button has a tooltip that shows its shortcut.

## Play it

1. Download **Kyoku v1.0.0** from the [Releases](../../releases) page of this repository and run it.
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

Then the quickest way is one of the two scripts made for users. Each one installs the dependencies, tidies the files with Prettier and then runs or builds the app:

- `npm run user`: starts Kyoku straight from the source.
- `npm run user:app`: builds `src-tauri/target/release/kyoku.exe`, a single file you can copy anywhere.

The first build compiles the Rust dependencies and takes a few minutes; later ones are quick.

For development, `npm install` once and then `npm run dev` starts the app from source. The other commands:

- `npm run build:exe`: builds `src-tauri/target/release/kyoku.exe`, a single file you can copy anywhere.
- `npm run build`: the same plus an installer in `src-tauri/target/release/bundle/nsis/`.
- `npm test`: runs the Rust unit tests.
- `npm run format`: formats the pages, JSON and Markdown with Prettier.

## How it is made

- `src-tauri/`: the Rust side (library scan, tags, playlists, menus, tray, windows).
- `src-tauri/src/update.rs`: the update check. The player page asks `api.github.com` for the latest release of the repository named in `REPO` (the only outside address allowed in `connect-src` in `tauri.conf.json`), and the app compares the tag with its own version. The version number lives in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`: change all three for a new release, and tag the release `vX.Y.Z`.
- `src/`: the pages (player, queue, playlists, metadata editor, mini-player). Plain HTML, CSS and ES modules with no front-end build step, so a changed page only needs `npm run dev` restarted.
- Settings and playlists are stored in a folder called `Kyoku` (on Windows `%APPDATA%\Kyoku`: `settings.json` and `playlists.json`). **File > Show settings file** opens it.
- The **File** menu also holds the less common options: show the settings and playlists files. The tray switch (**Enable tray**, `closeToTray`) and the metadata editing switch (`metadataEditing` in `settings.json`, `false` by default) is in **Preferences**, and the color mode is stored as `mode` (`dark`, `light` or `system`) in `settings.json`. The **Help** menu (Keyboard shortcuts F1, Toggle developer tools F12, About, Check for updates) is in every window that has a menu bar: the player, Playlists, Queue, metadata editor, About and Keyboard shortcuts windows. In the player window, **File > Minimize window** and **Close window** (Ctrl+M, Ctrl+W) only work while the tray is enabled and a song plays. The helper windows have **File > Close window** (Ctrl+W) and no minimize button.
