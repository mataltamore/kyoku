# Kyoku

A minimal, dark desktop music player built with [Tauri 2](https://tauri.app) (Rust backend, plain HTML/CSS/JS pages).
Point it at a folder: it scans that folder and all of its subfolders for `.opus` and `.mp3` files, shows them as a sortable,
searchable list and plays them. It can also edit tags and covers, keep playlists and a queue, and keep playing from the system tray.

Developed on Windows. Tauri is cross-platform, but other systems are untested (on Linux the system web view cannot play audio from
the app's own protocol, so playback needs Windows or macOS).

## Features

- **Library**: recursive scan of one source folder, streamed in batches; title, artist, album, genre, track, year, time and cover per song.
- **Search and sort**: search the title (or artist, album, genre, year, all fields); click a column header to sort; the advanced panel
  combines a search field with up to three sort levels (for example: search in Album, sort by Artist, then Track).
- **Playback**: seek, volume with mute, shuffle (endless), repeat all / one, spectrum visualizer, and a collapsible list of every tag and file detail.
  While a song plays the computer stays awake and the screen stays on, like a video player; nothing is blocked while paused.
- **Queue**: queued songs play before the normal order. Kept in memory only, gone when the app exits.
- **Playlists**: saved to disk. Create them from the right-click menu or from an advanced search, play them (in order or shuffled) through the queue.
- **Metadata editor**: edit ten tags and the cover of a song. No external tool needed.
- **Background mode** (off by default): closing the window keeps the app in the system tray and opens a small always-on-top mini-player in the bottom right corner; its open button brings the player window back. It only applies while a song plays: closing the player window (or the mini-player) with nothing playing exits the app.
- **Themes**: six accent colors. **Responsive** layout: a bottom player bar below 768 px, extra genre and year columns above 1200 px.

## Requirements

To run from source or build:

- [Rust](https://rustup.rs) (1.82 or newer). On Windows also the _Microsoft C++ Build Tools_ ("Desktop development with C++"), see the
  [Tauri prerequisites](https://tauri.app/start/prerequisites/). The WebView2 runtime is already part of Windows 11.
- Node.js (any current version), only to run the Tauri command line tool.

Running the built app needs nothing else: no Node.js, no Rust, no ffmpeg.

## Getting started

```
npm install
npm run dev
```

The first build compiles the Rust dependencies and takes a few minutes; later starts are quick. Until a source is chosen the list shows a hint:
choose **File > Change source** and pick your music folder; the choice is remembered.

| Command             | Result                                                                                                               |
| ------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `npm run dev`       | Runs the app from source.                                                                                            |
| `npm run build:exe` | `src-tauri/target/release/kyoku.exe`, a single file you can copy anywhere (needs WebView2, part of Windows 11).      |
| `npm run build`     | The above plus an installer in `src-tauri/target/release/bundle/nsis/`.                                              |
| `npm test`          | Rust unit tests (see Tests).                                                                                         |
| `npm run format`    | Formats the pages, JSON and Markdown with Prettier (`npm run format:check` only checks). Rust files are not covered. |

Pages are plain files in `src/`: there is no front-end build step. If a changed page does not show up, restart `npm run dev`.

**Moving from an earlier version**: the settings and playlists folder is now `Kyoku Config`. Rename the old folder (`%APPDATA%\local.minimal.musicplayer`) to `Kyoku Config`, or copy `playlists.json` and `settings.json` into the new one. The Electron version's folder works the same way (its **File > Show playlists file** opens it). `ffmpegPath` in `settings.json` is no longer used. A saved `theme` in `settings.json` is kept; green is only the default for a new install.

## Using the app

| Area          | What it does                                                                                                                                                                                                                                                                                              |
| ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Song list     | Click to select, double click or `Enter` to play, right click for **Add to queue**, **Add to playlist**, **Edit metadata**.                                                                                                                                                                               |
| Search bar    | Filters the list. The sliders button (or **View > Advanced search**) opens the advanced panel: search field, up to three sort levels, **Create playlist** (saves the songs shown, in the shown order), **Reset**.                                                                                         |
| Player panel  | Cover, title, artist, album / genre / track / time / year, visualizer, seek bar, transport, shuffle, repeat, volume, **Details**.                                                                                                                                                                         |
| **File** menu | Edit metadata, change source, reload player (re-reads settings, playlists and the library), show the settings / playlists files, exit.                                                                                                                                                                    |
| **View** menu | Queue and Playlists windows, advanced search, background mode, minimize / close window (background mode only), theme, developer tools.                                                                                                                                                                    |
| Mini-player   | Background mode only: it opens when you close the player window (the player window is hidden while it is open). The open button brings the player window back (the mini-player closes); the close button closes the mini-player and leaves only the tray icon (or exits the app when nothing is playing). |
| Tray          | Right click: **Show Kyoku**, **Exit**. Clicking the icon does nothing else. The icon is a vinyl record whose label follows the theme color.                                                                                                                                                               |

Every control has a tooltip showing its shortcut.

### Keyboard shortcuts

| Where                   | Keys                                                                                                                                                                            |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Player window           | `Space` play/pause, `N` next, `P` previous, `S` shuffle, `L` repeat (off, all, one), `M` mute, `-` / `+` volume, `Left` / `Right` seek 5 s, `D` details                         |
|                         | `Up` `Down` `Home` `End` move in the list, `Enter` play, `Q` add the selected song to the queue                                                                                 |
|                         | `Ctrl+F` search (`Esc` clears it), `Ctrl+Shift+F` advanced search, then `Ctrl+Shift+S` create playlist, `Ctrl+Shift+R` reset                                                    |
| Menus                   | `Ctrl+E` edit metadata, `Ctrl+O` change source, `Ctrl+R` reload player, `Ctrl+Shift+Q` queue, `Ctrl+Shift+P` playlists, `Ctrl+M` minimize, `Ctrl+W` close window, `Ctrl+Q` exit |
| Mini-player             | `Space` `N` `P` `S` `L` `M` `-` `+` `Left` `Right` as above (click it once to give it the focus), `O` open the player window, `Esc` close                                       |
| Playlists window        | `Ctrl+N` new, `Enter` play, `S` shuffle, `Q` add to queue, `F2` rename, `Delete` delete, `Up` `Down` choose, `Esc` close                                                        |
| Queue window            | `Ctrl+Delete` clear, `Esc` close (double click a song to play it now)                                                                                                           |
| Metadata editor         | `Ctrl+O` change cover, `Ctrl+Enter` confirm, `Esc` cancel                                                                                                                       |
| Name and delete windows | `Enter` confirm, `Esc` cancel                                                                                                                                                   |

Letter and arrow shortcuts are ignored while you type in the search box.

## Behavior worth knowing

- **Queue and playlists**: playing a playlist replaces the queue with its songs; **Add to queue** appends. After the queue ends, playback continues after the last song picked from the list.
  Shuffle and repeat exclude each other. Changing the source folder clears the queue.
- **Playlist songs** are stored as file paths. A song outside the current source folder (or deleted) is dimmed and skipped. Adding a song that is already in a playlist is ignored.
- **Metadata editing** changes only the tags and the cover: the audio stream is never touched, tags the editor does not show are kept, and mp3 tags are written as ID3v2.3.
  The file is edited as a copy and then replaces the original, so a failure never leaves a half-written song. The player lets go of the file meanwhile and then continues from the same position.
- **Song length** is read from the file; files whose length cannot be read show `--:--` until they are played.
- **Narrow windows** (under 768 px) hide the details list, the volume row and the album and year columns to make room for the bottom player bar.

## Settings and data files

Everything lives in a folder called `Kyoku Config`: on Windows `%APPDATA%\Kyoku Config` holds `settings.json` and `playlists.json`, and `%LOCALAPPDATA%\Kyoku Config` holds the web view's own storage. **File > Show settings file** (or **Show playlists file**) opens the first one.
The JSON files can be edited while the app is off, or followed by **File > Reload player**.

`settings.json`

| Key           | Default   | Meaning                                                                                    |
| ------------- | --------- | ------------------------------------------------------------------------------------------ |
| `sourceDir`   | `""`      | The music folder (set with **File > Change source**).                                      |
| `closeToTray` | `false`   | Background mode: closing the window hides it to the tray. Also in **View**.                |
| `theme`       | `"green"` | `green`, `blue`, `purple`, `red`, `yellow` or `orange`. Also in **View > Choose a theme**. |

`playlists.json`: `{ "playlists": [ { "id": "...", "name": "Road trip", "songs": ["C:\\Music\\a.mp3", "..."] } ] }`.
A playlist without an `id` gets one when the file is loaded; an unreadable file is copied to `playlists.json.broken` before anything is saved over it.

The volume and the mute state are remembered by the player window itself (web view storage).

## Project structure

```
src-tauri/                 The Rust side
  tauri.conf.json          App id, security policy (CSP), bundle settings
  capabilities/            Window permissions (events only; everything else is an app command)
  icons/                   App icons: a vinyl record, in the default theme's color (the .exe and installer icon)
    scripts/               icon-template.svg and icons.mjs (`npm run icons`): rebuilds every icon file
    themes/<name>/         The same icon in each theme's color (icon.svg, 64x64.png, 256x256.png), built into the app
  src/
    main.rs                Start-up, plugins, the list of commands
    settings.rs            settings.json, themes
    state.rs               Shared state, the "inside the source folder" check
    library.rs             Folder scan (streamed in batches), the track model, choosing the source
    tags.rs                Reading and writing tags and covers (lofty); Details and editor field tables
    playlist_store.rs      playlists.json: load, save, validate, edit
    protocol.rs            media:// (audio with Range) and cover:// (cover images) protocols
    windows.rs             Window creation defaults, modal behavior, focus, show/quit helpers
    menu.rs                Menu bar, row context menu, what every menu item does
    tray.rs                Tray icon and its click handling
    app_icon.rs            Tray and window icons in the selected theme's color
    mini.rs                Mini-player window placement
    prompt.rs  playlists.rs  queue.rs  editor.rs   Name/confirm window, Playlists, Queue, metadata editor
    power.rs               Keep the computer awake while a song plays
src/                       The pages (no build step)
  index.html  mini.html  playlists.html  queue.html  editor.html  prompt.html
  css/                     style.css (player + theme variables) and one small file per window
  js/
    api.js                 The only file that talks to the Rust side
    theme.js               Accent color, applied before the first paint
    util.js  icons.js      Shared helpers, SVG icons
    player/                Player window: library.js (list, rows, filter, sort, selection, loading), search.js (search box,
                           headers, advanced panel), order.js (queue, shuffle, repeat, history), audio.js (audio element,
                           controls, volume, details, mini-player bridge), visualizer.js, main.js (wiring, keyboard)
    mini.js  playlists.js  queue.js  editor.js  prompt.js   One file per helper window
```

How the pieces fit:

- The pages are plain HTML, CSS and ES modules, loaded straight from `src/`. `withGlobalTauri` exposes the Tauri API as `window.__TAURI__`, so no bundler is needed.
- The **player window owns playback, the library view and the queue**. The Rust side mirrors the queue (for the View menu and the Queue window).
  The Queue window, the mini-player and the Playlists window send events straight to the player window; it decides what to do with them.
- **Commands** (`#[tauri::command]` in Rust, one line each in `api.js`) do everything that needs the system: files, tags, menus, windows, playlists.
  Windows listen to **events** (`library:batch`, `queue:changed`, `theme:changed`, ...).
- Audio and covers are served by the `media://` and `cover://` protocols. Audio supports HTTP Range (seeking) and CORS (the visualizer needs it).
  Every file a page asks for (audio, cover, details, edits) must be an `.opus` / `.mp3` inside the source folder; anything else is refused.
- The accent color is one CSS variable, set by `theme.js` from the value the app injects into each window, and updated live when the theme changes.

### Common changes

| To...                        | Edit                                                                                                              |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Support another audio format | `AUDIO_TYPES` in `library.rs` (lofty reads many formats; add a label in `container_name` in `tags.rs`)            |
| Make another tag editable    | one line in `FIELDS` in `tags.rs`                                                                                 |
| Show another tag in Details  | one line in `TAG_ROWS` in `tags.rs`                                                                               |
| Add a theme color            | `THEMES` in `settings.rs`, the name in `ICONS` in `app_icon.rs`, then `npm run icons`                             |
| Change the app icon          | `src-tauri/icons/scripts/icon-template.svg`, then `npm run icons` (rebuilds every icon file, all themes included) |
| Change what a list row shows | `renderRow` in `src/js/player/library.js`, plus `--cols` in `css/style.css` and the header in `index.html`        |
| Add a command                | a `#[tauri::command]` function, its name in `generate_handler!` in `main.rs`, one line in `src/js/api.js`         |
| Add a menu item              | `menu::build` (the item) and `menu::handle` (what it does) in `menu.rs`                                           |

## Tests

`npm test` runs the Rust unit tests: path safety, Range headers, the playlist store, the library scan, and tag reading/writing on real
`.mp3` and `.opus` files (the last ones need `ffmpeg` on the `PATH` to create the sample songs, and are skipped without it).
