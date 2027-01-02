// The Albums and Playlists views (View > Show library as): the main window shows cards with the cover of the
// first song of each album / playlist instead of the list of songs. A click opens one: the same song list as
// always, limited to that album or playlist (library.js `collection`), with a bar to go back.
// The albums are made from the songs the search finds (`view`); the playlists come from the app.
import { api, coverUrl } from '../api.js';
import { el, showCover } from '../util.js';
import { icons } from '../icons.js';
import { getView, getTrack, getFilter, getCollection, setCollection, isLoading, trackIndexByPath } from './library.js';
import { paintSort, withArrow, clearSearch } from './search.js';
import { playPaths } from './order.js';
import { setAlbumsView } from './columns.js';

const $ = (id) => document.getElementById(id);
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const norm = (s) =>
  String(s)
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

let mode = 'songs'; // songs | albums | playlists
let playlists = []; // [{ id, name, songs: [path] }]
let savedSorts = null; // the sort levels to restore when an album / playlist is closed
let lastClosed = null; // { kind, id } of the album / playlist closed with the back button: the forward button opens it again
let frame = 0;

// Sorting the cards (the bar above them). The choice is remembered for each view between runs.
const SORT_KEY = 'kyoku.cardSort';
const SORT_LABELS = { order: 'Creation order', name: 'Name (A-Z)', songs: 'Number of songs', time: 'Total time' };
const SORT_CHOICES = { albums: ['name', 'songs', 'time'], playlists: ['order', 'name', 'songs', 'time'] };
const sorts = { albums: { key: 'songs', dir: -1 }, playlists: { key: 'order', dir: 1 } };
try {
  const saved = JSON.parse(localStorage.getItem(SORT_KEY)) || {};
  for (const view of Object.keys(sorts)) {
    const s = saved[view];
    if (s && SORT_CHOICES[view].includes(s.key) && (s.dir === 1 || s.dir === -1))
      sorts[view] = { key: s.key, dir: s.dir };
  }
} catch {
  /* nothing saved, or unreadable: the defaults */
}

// Covers are requested only for cards scrolled into view
const observer = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      observer.unobserve(e.target);
      showCover(e.target, e.target.dataset.path ? coverUrl(e.target.dataset.path) : '');
    }
  },
  { root: $('grid') },
);

// ---------- What is on screen ----------
// "2 songs", "1 h 25 min"
const songsText = (n) => `${n} ${n === 1 ? 'song' : 'songs'}`;
function timeText(seconds) {
  const minutes = Math.round(seconds / 60);
  if (seconds > 0 && minutes < 1) return '1 min';
  return minutes >= 60
    ? `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')} min`
    : `${minutes} min`;
}
const totalTime = (tracks) => tracks.reduce((sum, t) => sum + (t.duration > 0 ? t.duration : 0), 0);

export const gridShown = () => mode !== 'songs' && !getCollection();

function syncScreen() {
  const grid = gridShown();
  $('grid').hidden = !grid;
  $('grid-bar').hidden = !grid;
  $('library').classList.toggle('grid-mode', grid); // no search bar over the cards (style.css)
  $('scroll').hidden = grid;
  $('collection-bar').hidden = !getCollection();
}

// ---------- Cards ----------
function albumsOfView() {
  const groups = new Map();
  for (const i of getView()) {
    const t = getTrack(i);
    const name = (t.album || '').trim();
    const key = norm(name);
    let g = groups.get(key);
    if (!g)
      groups.set(key, (g = { kind: 'album', id: key, name: name || 'Unknown album', unknown: !name, tracks: [] }));
    g.tracks.push(t);
  }
  const byTrack = (a, b) => (a.track || 1e9) - (b.track || 1e9) || collator.compare(a.title, b.title);
  const list = [...groups.values()];
  for (const g of list) {
    g.tracks.sort(byTrack);
    g.paths = g.tracks.map((t) => t.path);
    g.cover = g.paths[0]; // the first song of the album
    g.songs = g.paths.length;
    g.time = totalTime(g.tracks);
    g.meta = `${songsText(g.songs)} \u00b7 ${timeText(g.time)}`;
    const artists = new Set(g.tracks.map((t) => t.artist));
    g.sub = artists.size === 1 ? [...artists][0] : 'Various artists';
  }
  return list;
}

function playlistsOfView() {
  const byPath = trackIndexByPath();
  const words = norm(getFilter().query.trim()).split(/\s+/).filter(Boolean);
  const shown = words.length ? new Set(getView().map((i) => getTrack(i).path)) : null;
  const list = [];
  for (const p of playlists) {
    const paths = p.songs.filter((s) => byPath.has(s));
    const nameMatch = words.every((w) => norm(p.name).includes(w));
    if (shown && !nameMatch && !paths.some((s) => shown.has(s))) continue;
    const time = totalTime(paths.map((s) => getTrack(byPath.get(s))));
    list.push({
      kind: 'playlist',
      id: p.id,
      name: p.name,
      paths,
      cover: paths[0] ?? '', // the first song of the playlist that is in the library
      songs: paths.length,
      time,
      sub: `${songsText(paths.length)} \u00b7 ${timeText(time)}`,
    });
  }
  return list;
}

// The cards in the chosen order. Equal values (and the unknown album) keep a name order.
function sortCards(list) {
  const { key, dir } = sorts[mode];
  const byName = (a, b) => a.unknown - b.unknown || collator.compare(a.name, b.name);
  if (key === 'order') return list; // the order of the Playlists window
  const value = { songs: (c) => c.songs, time: (c) => c.time }[key];
  const unknown = (c) => Number(!!c.unknown); // the unknown album stays last
  return list.sort(
    (a, b) =>
      unknown(a) - unknown(b) ||
      (value ? dir * (value(a) - value(b)) : dir * collator.compare(a.name, b.name)) ||
      byName(a, b),
  );
}

// The bar above the cards: what to sort by and in which direction (for the current view)
function syncSortBar() {
  if (mode === 'songs') return;
  const select = $('grid-sort');
  select.replaceChildren(...SORT_CHOICES[mode].map((key) => new Option(SORT_LABELS[key], key)));
  select.value = sorts[mode].key;
  const { key, dir } = sorts[mode];
  const direction = $('grid-dir');
  direction.hidden = key === 'order';
  direction.innerHTML = dir === -1 ? icons.arrowDown : icons.arrowUp;
  direction.title = dir === 1 ? 'Ascending (click for descending)' : 'Descending (click for ascending)';
}

function saveSort() {
  try {
    localStorage.setItem(SORT_KEY, JSON.stringify(sorts));
  } catch {
    /* not kept this time */
  }
  syncSortBar();
  refresh();
}

function card(c) {
  const box = el('div', 'card');
  const art = el('div', 'card-art'); // the cover box (its content is replaced by the image) and the play button over it
  const cover = el('div', 'card-cover');
  cover.dataset.path = c.cover || '';
  showCover(cover, ''); // the vinyl first; the real cover replaces it when the card is in view
  if (c.cover) observer.observe(cover);
  const play = el('button', 'card-play');
  play.innerHTML = icons.play;
  play.title = `Play ${c.kind === 'album' ? 'the album' : 'the playlist'}`;
  play.hidden = !c.paths.length;
  play.onclick = (e) => {
    e.stopPropagation();
    playPaths(c.paths, 'play');
  };
  art.append(cover, play);
  const title = el('div', 'card-title', c.name);
  const sub = el('div', 'card-sub', c.sub);
  box.title = [c.name, c.sub, c.meta].filter(Boolean).join('\n');
  box.append(art, title, sub);
  if (c.meta) box.appendChild(el('div', 'card-meta', c.meta));
  box.onclick = () => open(c);
  box.tabIndex = 0; // reachable with Tab; Enter or Space opens it
  box.onkeydown = (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    e.stopPropagation(); // Space must not toggle the playback here
    e.preventDefault();
    open(c);
  };
  return box;
}

function message(text) {
  $('grid').classList.add('message'); // no padding around a message (style.css)
  $('grid').replaceChildren(el('div', 'empty', text));
}

// Draws the cards (once per frame at most: the library sends many batches while it loads)
export function refresh() {
  if (!frame)
    frame = requestAnimationFrame(() => {
      frame = 0;
      draw();
    });
}

// Next to the title of an opened album / playlist: the songs shown and their total time
function updateCount() {
  const tracks = getView().map((i) => getTrack(i));
  $('collection-count').textContent = `${songsText(tracks.length)} \u00b7 ${timeText(totalTime(tracks))}`;
}

function draw() {
  syncScreen();
  if (getCollection()) updateCount();
  if (!gridShown()) return;
  if (isLoading()) return message('Loading...');
  const list = sortCards(mode === 'albums' ? albumsOfView() : playlistsOfView());
  if (!list.length) {
    const searching = getFilter().query.trim();
    return message(
      searching
        ? 'Nothing found.'
        : mode === 'albums'
          ? 'No songs yet. Start by choosing your music folder: File > Change source.'
          : 'No playlists yet. Right click a song > Add to playlist, or use the Playlists window.',
    );
  }
  const frag = document.createDocumentFragment();
  for (const c of list) frag.appendChild(card(c));
  const top = $('grid').scrollTop;
  $('grid').classList.remove('message');
  $('grid').replaceChildren(frag);
  $('grid').scrollTop = top;
}

// ---------- Opening and closing an album / playlist ----------
function open(c) {
  savedSorts = getFilter().sorts.map((s) => ({ ...s }));
  $('collection-title').textContent = c.name;
  $('collection-back').title = `Back to ${mode === 'albums' ? 'Albums' : 'Playlists'} (Esc)`;
  // an album in track order, a playlist in its own order (no sort levels)
  const sorts =
    c.kind === 'album'
      ? [
          { key: 'track', dir: 1 },
          { key: 'title', dir: 1 },
        ]
      : [];
  setCollection({ kind: c.kind, id: c.id, name: c.name, paths: c.paths }, sorts);
  paintSort();
  syncScreen();
  $('scroll').scrollTop = 0;
}

// Returns false when nothing was open
export function closeCollection() {
  const open = getCollection();
  if (!open) return false;
  lastClosed = { kind: open.kind, id: open.id };
  setCollection(null, savedSorts ?? [{ key: 'title', dir: 1 }]);
  savedSorts = null;
  if (mode !== 'songs') clearSearch(); // back to the cards, which have no search bar: no search left behind
  paintSort();
  syncScreen();
  refresh();
  return true;
}

// Mouse forward button: opens again what the back button closed. Returns false when there is nothing to open.
export function reopenCollection() {
  if (!lastClosed || getCollection() || !gridShown()) return false;
  const list = mode === 'albums' ? albumsOfView() : playlistsOfView();
  const again = list.find((c) => c.kind === lastClosed.kind && c.id === lastClosed.id);
  lastClosed = null;
  if (!again) return false;
  open(again);
  return true;
}

function setMode(name) {
  if (name === mode) return;
  closeCollection();
  lastClosed = null; // another view: nothing to go forward to
  mode = name;
  setAlbumsView(mode === 'albums'); // an opened album: no Album column (every song has the same album)
  if (mode !== 'songs') clearSearch(); // the cards have no search bar
  syncSortBar();
  syncScreen();
  refresh();
}

// A playlist changed: the cards follow, and so does an opened playlist (or it closes when it is gone)
async function reloadPlaylists() {
  playlists = await api.playlistsSongs();
  const current = getCollection();
  if (current?.kind === 'playlist') {
    const p = playlists.find((x) => x.id === current.id);
    if (!p) closeCollection();
    else {
      const byPath = trackIndexByPath();
      $('collection-title').textContent = p.name;
      setCollection({ ...current, name: p.name, paths: p.songs.filter((s) => byPath.has(s)) }, getFilter().sorts);
    }
  }
  refresh();
}

export function initCollections() {
  $('collection-back').innerHTML = icons.back;
  $('collection-back').onclick = closeCollection;
  withArrow($('grid-sort')); // the drop-down list with the app's arrow
  $('grid-sort').onchange = (e) => {
    sorts[mode].key = e.target.value;
    saveSort();
  };
  $('grid-dir').onclick = () => {
    sorts[mode].dir = -sorts[mode].dir;
    saveSort();
  };
  api.onLibraryView(setMode);
  api.onPlaylists(reloadPlaylists);
  api.playlistsSongs().then((list) => {
    playlists = list;
    refresh();
  });
  api.libraryView().then(setMode);
}
