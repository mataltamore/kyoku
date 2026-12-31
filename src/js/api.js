// The only file that knows how the pages talk to the Rust side (src-tauri/src).
//   commands: api.name(...) calls a #[tauri::command] and returns its result
//   events:   api.onName(callback) listens to an event sent by the Rust side or by another window
// Windows talk to each other directly with events (to the player window, to the mini-player); everything that
// touches files, menus or windows goes through a command.
const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen, emitTo } = window.__TAURI__.event;

const on = (event) => (callback) => {
  listen(event, (e) => callback(e.payload));
};
const send = (window, event) => (payload) => emitTo(window, event, payload).catch(() => {}); // the window may be gone

// ---------- Files served by the app (src-tauri/src/protocol.rs) ----------
export const mediaUrl = (file) => convertFileSrc(file, 'media');

// A cover is requested by URL; a changed cover gets a new version number so the old image is not reused.
const coverVersions = new Map();
export const coverUrl = (file) => `${convertFileSrc(file, 'cover')}?v=${coverVersions.get(file) ?? 0}`;
export const bumpCover = (file) => coverVersions.set(file, (coverVersions.get(file) ?? 0) + 1);

export const api = {
  // ---- every window
  closeWindow: () => invoke('close_window'),
  aboutInfo: () => invoke('about_info'),
  aboutOpen: () => invoke('about_open'),
  updateReport: (tag, error) => invoke('update_report', { tag, error }),
  onUpdateCheck: on('update:check'),

  // ---- player window: library
  getSource: () => invoke('library_source'),
  scan: () => invoke('library_scan'),
  getDetails: (file) => invoke('library_details', { file }),
  onStart: on('library:start'),
  onBatch: on('library:batch'),
  onReload: on('library:reload'),

  // ---- player window: playing state (keeps the computer awake while a song plays)
  setPlaying: (playing) => invoke('set_playing', { playing: !!playing }),

  // ---- player window: selection, menus, search
  setSelection: (file) => invoke('set_selection', { file }),
  showRowMenu: (file) => invoke('show_row_menu', { file }),

  // ---- every window with a menu: a key of the menu (see menukeys.js)
  menuShortcut: (id) => invoke('menu_shortcut', { id }),

  // ---- player window: what the main window shows (View > Show library as): songs | albums | playlists
  libraryView: () => invoke('library_view'),
  onLibraryView: on('library:view'),
  playlistsSongs: () => invoke('playlists_songs'),

  // ---- player window: the columns of the song list (kept in settings.json): { collapsed, hidden } and the changes of
  // the hidden ones (View > Show columns)
  columnsGet: () => invoke('columns_get'),
  onColumnsHidden: on('columns:hidden'),
  columnsSet: (collapsed) => invoke('columns_set', { collapsed }),

  // ---- player window: metadata editor coordination (the file is released while its tags are rewritten)
  onRelease: on('player:release'),
  onTrackUpdated: on('track:updated'),

  // ---- player window: queue and playlists
  queueSync: (list) => invoke('queue_sync', { list }),
  openQueue: () => invoke('queue_open'),
  onQueueAdd: on('queue:add'),
  onQueueCommand: on('queue:command'),
  playlistFromList: (payload) => invoke('playlist_from_list', { payload }),
  onPlaylistPlay: on('playlist:play'),

  // ---- player window: mini-player bridge (publishes its state while the mini-player is open, runs its commands)
  onMiniActive: on('mini:active'),
  miniTrack: send('mini', 'mini:track'),
  miniCover: send('mini', 'mini:cover'),
  miniStatus: send('mini', 'mini:status'),
  onPlayerCommand: on('player:command'),

  // ---- mini-player window
  miniReady: () => send('player', 'mini:active')(true),
  // close (exits the app) and open (shows the player window) are handled by the app; everything else is a command for the player window
  miniCommand: (command) => {
    if (command.type === 'close') return invoke('mini_exit');
    if (command.type === 'open') return invoke('player_show');
    return send('player', 'player:command')(command);
  },
  miniResize: (height) => invoke('mini_resize', { height }),
  miniDrag: () => invoke('mini_drag'),
  onMiniTrack: on('mini:track'),
  onMiniCover: on('mini:cover'),
  onMiniStatus: on('mini:status'),

  // ---- queue window
  queueGet: () => invoke('queue_get'),
  queueCommand: (command) => send('player', 'queue:command')(command),
  onQueue: on('queue:changed'),

  // ---- playlists window (playlistsList and onPlaylists are also used by the player window)
  playlistsList: () => invoke('playlists_list'),
  playlistGet: (id) => invoke('playlist_get', { id }),
  playlistNew: () => invoke('playlist_new'),
  playlistRename: (id) => invoke('playlist_rename', { id }),
  playlistDelete: (id) => invoke('playlist_delete', { id }),
  playlistRemoveSong: (id, index) => invoke('playlist_remove_song', { id, index }),
  playlistMove: (from, to) => invoke('playlist_move', { from, to }),
  playlistMoveSong: (id, from, to) => invoke('playlist_move_song', { id, from, to }),
  playlistPlay: (command) => invoke('playlist_play', { command }),
  onPlaylists: on('playlists:changed'),

  // ---- name prompt / confirmation window
  promptInit: () => invoke('prompt_init'),
  promptSubmit: (value) => invoke('prompt_submit', { value }),
  promptCancel: () => invoke('prompt_cancel'),
  promptResize: (height) => invoke('prompt_resize', { height }),

  // ---- metadata editor window
  editorGet: () => invoke('editor_get'),
  editorPickCover: () => invoke('editor_pick_cover'),
  editorSave: (values) => invoke('editor_save', { values }),
  editorCancel: () => invoke('editor_cancel'),
};
