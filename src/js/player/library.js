// The library list: tracks, rows, search + sort (the `view`), selection and loading from the app in batches.
// Which song plays is decided in order.js; the search controls live in search.js. They talk to this file through
// the exported functions and the hooks given to initLibrary.
import { api, coverUrl } from '../api.js';
import { fmt, el, showCover } from '../util.js';
import { icons } from '../icons.js';

const $ = (id) => document.getElementById(id);

// ---------- State ----------
// tracks and rowEls are indexed by "track index" (scan order); selected, playing and the entries of `view`
// are track indices. view = the track indices shown now (filtered + sorted), in display order.
let tracks = [],
  rowEls = [],
  view = [];
let selected = -1,
  playing = -1,
  loading = false;

// What the search controls choose. scope: the field the search text is matched against (title | artist | album |
// genre | year | all). sorts: first = primary; key: title | artist | album | genre | track | duration | year.
// collection: null, or an opened album / playlist { kind, id, name, paths }: only its songs are listed (in the order of
// `paths` when there are no sort levels, e.g. a playlist).
const filter = { query: '', scope: 'title', sorts: [{ key: 'title', dir: 1 }], collection: null };

let scanId = null,
  scanDir = '',
  scanTotal = 0;
let hooks = {}; // onPlay(i), onReset(), onSourceChanged(), onViewChanged(view)

export const getTrack = (i) => tracks[i];
export const getView = () => view;
export const getSelected = () => selected;
export const getFilter = () => filter;
export const getCollection = () => filter.collection;
export const isLoading = () => loading;
export const indexOfPath = (path) => tracks.findIndex((t) => t.path === path);
export const trackIndexByPath = () => new Map(tracks.map((t, i) => [t.path, i]));

// ---------- Rows ----------
const durText = (sec) => (sec > 0 ? fmt(sec) : '--:--');

// Covers are requested only for rows scrolled into view
const observer = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      observer.unobserve(e.target);
      const t = tracks[e.target.dataset.index];
      if (t) showCover(e.target.querySelector('.r-cover'), coverUrl(t.path));
    }
  },
  { root: $('scroll') },
);

// Row template: edit this to change what a row shows.
// Keep the column order in sync with --cols in style.css and the header in index.html.
function renderRow(t, i) {
  const row = el('div', 'row');
  row.dataset.index = i;
  row.innerHTML = `
    <div class="r-cover">${icons.note}</div>
    <div class="r-title"></div>
    <div class="r-muted r-artist"></div>
    <div class="r-muted r-album c-album"></div>
    <div class="r-muted r-genre c-genre"></div>
    <div class="r-muted r-track c-track"></div>
    <div class="r-muted r-dur"></div>
    <div class="r-muted r-year c-year"></div>`;
  row.querySelector('.r-title').textContent = t.title;
  row.querySelector('.r-artist').textContent = t.artist;
  row.querySelector('.r-album').textContent = t.album;
  row.querySelector('.r-genre').textContent = t.genre;
  row.querySelector('.r-track').textContent = t.track ?? '';
  row.querySelector('.r-dur').textContent = durText(t.duration);
  row.querySelector('.r-year').textContent = t.year ?? '';
  row.onclick = () => select(i); // single click: select
  row.ondblclick = () => hooks.onPlay(i); // double click: play
  row.oncontextmenu = (e) => {
    // right click: select + context menu
    e.preventDefault();
    select(i);
    api.showRowMenu(t.path);
  };
  return row;
}

function addTrack(t) {
  const i = tracks.length;
  tracks.push(t);
  const row = renderRow(t, i);
  rowEls.push(row);
  observer.observe(row);
}

// A track was edited: its row is drawn again and the view is recomputed (the title may have changed)
export function replaceTrack(i, track) {
  tracks[i] = track;
  rowEls[i] = renderRow(track, i);
  observer.observe(rowEls[i]);
  applyView();
  scrollToSelected();
}

// A duration the tag scan could not provide, learned when the song was played
export function fillDuration(path, seconds) {
  const i = indexOfPath(path);
  if (i < 0 || tracks[i].duration) return;
  tracks[i].duration = seconds;
  rowEls[i].querySelector('.r-dur').textContent = durText(seconds);
}

// ---------- Filter and sort ----------
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });
const NUMERIC = new Set(['duration', 'year', 'track']);
const isEmpty = (v) => v === '' || v == null || v === 0;
// lower-case, accent-insensitive text for searching
const norm = (s) =>
  String(s)
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

// Multi-level compare: the next level only decides when the previous ones are equal
function compare(a, b) {
  for (const { key, dir } of filter.sorts) {
    const x = tracks[a][key],
      y = tracks[b][key];
    const ex = isEmpty(x),
      ey = isEmpty(y);
    if (ex !== ey) return ex ? 1 : -1; // empty values always last
    if (ex) continue;
    const r = NUMERIC.has(key) ? Number(x) - Number(y) : collator.compare(String(x), String(y));
    if (r) return r * dir;
  }
  return a - b;
}

// Normalized text of the searched field(s), cached per track
const SEARCH_FIELDS = ['title', 'artist', 'album', 'genre', 'year'];
function searchText(t) {
  const cache = (t._s ??= {});
  const { scope } = filter;
  if (cache[scope] === undefined) {
    cache[scope] = norm(scope === 'all' ? SEARCH_FIELDS.map((f) => t[f] ?? '').join(' ') : (t[scope] ?? ''));
  }
  return cache[scope];
}

function emptyMessage() {
  if (tracks.length)
    return `Nothing found for "${filter.query.trim()}" in ${filter.scope === 'all' ? 'any field' : filter.scope}.`;
  return scanDir
    ? 'No supported audio files (mp3, opus, flac, ogg, wav, m4a, aac) found in this folder.'
    : 'Start by choosing your music folder: File > Change source.';
}

// Recomputes `view` from the search text and the sort levels, then redraws the rows
export function applyView() {
  const words = norm(filter.query.trim()).split(/\s+/).filter(Boolean); // every word must match
  const order = filter.collection ? new Map(filter.collection.paths.map((p, n) => [p, n])) : null;
  view = [];
  for (let i = 0; i < tracks.length; i++) {
    if (order && !order.has(tracks[i].path)) continue;
    if (!words.length || words.every((w) => searchText(tracks[i]).includes(w))) view.push(i);
  }
  if (filter.sorts.length) view.sort(compare);
  else if (order) view.sort((a, b) => order.get(tracks[a].path) - order.get(tracks[b].path)); // playlist order

  if (!view.length && !loading) {
    $('rows').replaceChildren(el('div', 'empty', emptyMessage()));
  } else {
    const frag = document.createDocumentFragment();
    for (const i of view) frag.appendChild(rowEls[i]);
    $('rows').replaceChildren(frag);
  }
  paint();
  updateCount();
  hooks.onViewChanged(view);
}

// Coalesces many calls (library batches) into one redraw per frame
let viewFrame = 0;
const scheduleView = () => {
  if (!viewFrame)
    viewFrame = requestAnimationFrame(() => {
      viewFrame = 0;
      applyView();
    });
};

function updateCount() {
  if (loading) return;
  const n = tracks.length;
  $('lib-count').textContent = view.length === n ? `${n} tracks` : `${view.length} / ${n} tracks`;
  $('collection-count').textContent = `${view.length} ${view.length === 1 ? 'song' : 'songs'}`;
}

// Opens an album / playlist (or closes it with null) with the sort levels to use meanwhile
export function setCollection(collection, sorts) {
  filter.collection = collection;
  filter.sorts = sorts;
  applyView();
}

// Used by search.js
export function setQuery(query) {
  filter.query = query;
  applyView();
}
export function setScope(scope, apply = true) {
  filter.scope = scope;
  if (apply) applyView();
}
export function setSorts(sorts) {
  filter.sorts = sorts;
  applyView();
  if (selected >= 0) scrollToSelected();
}

// ---------- Selection ----------
function paint() {
  for (const row of $('rows').children) {
    if (!row.dataset.index) continue; // the empty-state message
    const i = +row.dataset.index;
    row.classList.toggle('selected', i === selected);
    row.classList.toggle('playing', i === playing);
  }
}

export function scrollToSelected() {
  const row = rowEls[selected];
  if (row && row.isConnected) row.scrollIntoView({ block: 'nearest' });
}

export function select(i) {
  if (!tracks[i]) return;
  selected = i;
  api.setSelection(tracks[i].path); // enables File > Edit metadata
  paint();
  scrollToSelected();
}

export function move(delta) {
  if (!view.length) return;
  const pos = view.indexOf(selected);
  select(view[pos < 0 ? 0 : Math.max(0, Math.min(view.length - 1, pos + delta))]);
}

export const selectFirst = () => view.length && select(view[0]);
export const selectFirstIfOutsideView = () => view.length && !view.includes(selected) && select(view[0]);
export const selectLast = () => view.length && select(view[view.length - 1]);

// The song that is playing now gets the "playing" look
export function setPlayingIndex(i) {
  playing = i;
  paint();
}

// ---------- Loading (streamed in batches) ----------
function setProgress(mode, pct = 0) {
  $('progress').className = mode; // off | indeterminate | determinate
  $('progress').firstElementChild.style.width = mode === 'determinate' ? pct + '%' : '';
}

function showSkeleton() {
  const frag = document.createDocumentFragment();
  for (let i = 0; i < 10; i++) {
    const row = el('div', 'row skeleton');
    row.innerHTML = `<div class="r-cover"></div><div class="sk"></div><div class="sk"></div>
      <div class="sk c-album"></div><div class="sk c-genre"></div><div class="sk c-track"></div><div class="sk"></div><div class="sk c-year"></div>`;
    frag.appendChild(row);
  }
  $('rows').replaceChildren(frag);
}

let loadToken = 0;

// (Re)loads the library: forget everything, then scan the source folder
export function load() {
  const token = ++loadToken;
  scanId = null; // ignore events from any older scan
  tracks = [];
  rowEls = [];
  view = [];
  selected = playing = -1;
  loading = true;
  hooks.onReset();
  $('rows').replaceChildren();
  api.setSelection(null);
  api.getSource().then((dir) => {
    if (token !== loadToken) return; // another load started meanwhile
    if (dir) startScan();
    else showNoSource();
  });
}

function startScan() {
  $('lib-count').textContent = 'Loading...';
  setProgress('indeterminate');
  showSkeleton();
  api.scan().then((res) => {
    if (res.id !== scanId) return; // superseded by a newer scan
    loading = false;
    setProgress('off');
    applyView();
  });
}

// No source folder yet: no loading effect, just the hint to choose one
function showNoSource() {
  if (scanDir) hooks.onSourceChanged(); // the source was removed: queued files no longer apply
  scanDir = '';
  loading = false;
  setProgress('off');
  $('lib-path').textContent = 'No source selected';
  applyView();
}

export function initLibrary(h) {
  hooks = h;
  api.onReload(load);
  api.onStart((d) => {
    if (scanDir && d.dir !== scanDir) hooks.onSourceChanged(); // new source: queued files no longer apply
    scanId = d.id;
    scanDir = d.dir;
    scanTotal = d.total;
    $('lib-path').textContent = d.dir || 'No source selected';
    if (d.total) setProgress('determinate', 0);
  });
  api.onBatch((d) => {
    if (d.id !== scanId) return;
    for (const t of d.tracks) addTrack(t);
    scheduleView(); // also replaces the skeleton rows
    $('lib-count').textContent = `Loading ${d.done} / ${scanTotal}`;
    setProgress('determinate', (d.done / scanTotal) * 100);
  });
  load();
}
