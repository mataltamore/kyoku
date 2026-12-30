// The Albums and Playlists views (View > Show library): the main window shows cards with the cover of the
// first song of each album / playlist instead of the list of songs. A click opens one: the same song list as
// always, limited to that album or playlist (library.js `collection`), with a bar to go back.
// The albums are made from the songs the search finds (`view`); the playlists come from the app.
import { api, coverUrl } from '../api.js';
import { el, showCover } from '../util.js';
import { icons } from '../icons.js';
import { getView, getTrack, getFilter, getCollection, setCollection, isLoading, trackIndexByPath } from './library.js';
import { paintSort } from './search.js';
import { playPaths } from './order.js';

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
export const gridShown = () => mode !== 'songs' && !getCollection();

function syncScreen() {
  const grid = gridShown();
  $('grid').hidden = !grid;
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
    if (!g) groups.set(key, (g = { kind: 'album', id: key, name: name || 'Unknown album', unknown: !name, tracks: [] }));
    g.tracks.push(t);
  }
  const byTrack = (a, b) => (a.track || 1e9) - (b.track || 1e9) || collator.compare(a.title, b.title);
  const list = [...groups.values()];
  for (const g of list) {
    g.tracks.sort(byTrack);
    g.paths = g.tracks.map((t) => t.path);
    g.cover = g.paths[0]; // the first song of the album
    const artists = new Set(g.tracks.map((t) => t.artist));
    g.sub = artists.size === 1 ? [...artists][0] : 'Various artists';
  }
  return list.sort((a, b) => a.unknown - b.unknown || collator.compare(a.name, b.name));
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
    list.push({
      kind: 'playlist',
      id: p.id,
      name: p.name,
      paths,
      cover: paths[0] ?? '', // the first song of the playlist that is in the library
      sub: `${paths.length} ${paths.length === 1 ? 'song' : 'songs'}`,
    });
  }
  return list;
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
  box.title = `${c.name}\n${c.sub}`;
  box.append(art, title, sub);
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

function draw() {
  syncScreen();
  if (!gridShown()) return;
  if (isLoading()) return message('Loading...');
  const list = mode === 'albums' ? albumsOfView() : playlistsOfView();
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
  $('grid').replaceChildren(frag);
  $('grid').scrollTop = top;
}

// ---------- Opening and closing an album / playlist ----------
function open(c) {
  savedSorts = getFilter().sorts.map((s) => ({ ...s }));
  $('collection-title').textContent = c.name;
  $('collection-back').title = `Back to ${mode === 'albums' ? 'Albums' : 'Playlists'} (Esc)`;
  // an album in track order, a playlist in its own order (no sort levels)
  const sorts = c.kind === 'album' ? [{ key: 'track', dir: 1 }, { key: 'title', dir: 1 }] : [];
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
  api.onLibraryView(setMode);
  api.onPlaylists(reloadPlaylists);
  api.playlistsSongs().then((list) => {
    playlists = list;
    refresh();
  });
  api.libraryView().then(setMode);
}
