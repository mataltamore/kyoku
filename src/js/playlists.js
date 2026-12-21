// Playlists window: playlist names on the left, the songs of the selected playlist on the right.
// Everything is stored by the app and played by the player window; this page only shows it and sends commands.
import { api, coverUrl } from './api.js';
import { fmt, el, keepFocusOffButtons, showCover, flashButton } from './util.js';
import { icons } from './icons.js';

const $ = (id) => document.getElementById(id);
let lists = []; // [{ id, name, count }]
let current = null; // { id, name, tracks: [{ path, title, artist, duration, missing }] }
let selectedId = null;
let loadToken = 0;

// ---------- Left: playlist names ----------
function renderSide() {
  if (!lists.length) {
    $('pl-list').replaceChildren(
      el('div', 'pl-none', 'No playlists yet. Use + to create one, or right click a song > Add to playlist.'),
    );
    return;
  }
  const frag = document.createDocumentFragment();
  for (const l of lists) {
    const row = el('div', 'pl-item' + (l.id === selectedId ? ' selected' : ''));
    row.title = l.name;
    row.append(el('span', 'pl-name', l.name), el('span', 'pl-count', l.count));
    row.onclick = () => select(l.id);
    frag.appendChild(row);
  }
  $('pl-list').replaceChildren(frag);
}

// ---------- Right: songs ----------
function renderMain() {
  const has = !!current;
  const songs = has ? current.tracks : [];
  const playable = songs.some((t) => !t.missing);
  for (const id of ['pl-play', 'pl-shuffle', 'pl-queue']) $(id).disabled = !playable;
  for (const id of ['pl-rename', 'pl-delete']) $(id).disabled = !has;

  $('pl-title').textContent = has ? current.name : '';
  const total = songs.reduce((s, t) => s + (t.duration || 0), 0);
  const missing = songs.filter((t) => t.missing).length;
  $('pl-sub').textContent = has
    ? `${songs.length} ${songs.length === 1 ? 'song' : 'songs'}${total > 0 ? ', ' + fmt(total) : ''}${missing ? `, ${missing} not found` : ''}`
    : '';

  if (!has || !songs.length) {
    $('pl-songs').replaceChildren(
      el(
        'div',
        'pls-empty',
        has
          ? 'This playlist is empty. Right click a song in the player and choose Add to playlist.'
          : 'Select or create a playlist.',
      ),
    );
    return;
  }

  const frag = document.createDocumentFragment();
  songs.forEach((t, i) => {
    const row = el('div', 'pls-row' + (t.missing ? ' missing' : ''));
    row.title = t.missing
      ? 'Not found in the current library (outside the source folder or deleted)'
      : 'Double click to play from here';
    if (!t.missing) row.ondblclick = () => api.playlistPlay({ id: current.id, start: i, mode: 'play' });

    const cover = el('div', 'r-cover pls-cover');
    showCover(cover, t.missing ? '' : coverUrl(t.path));

    const main = el('div', 'pls-main');
    main.append(el('div', 'pls-title', t.title), el('div', 'pls-artist', t.artist));

    const remove = el('button', 'pls-remove');
    remove.title = 'Remove from playlist';
    remove.innerHTML = icons.close;
    remove.onclick = (e) => {
      e.stopPropagation();
      api.playlistRemoveSong(current.id, i);
    };

    row.append(
      el('div', 'pls-num', i + 1),
      cover,
      main,
      el('div', 'pls-time', t.duration > 0 ? fmt(t.duration) : '--:--'),
      remove,
    );
    frag.appendChild(row);
  });
  $('pl-songs').replaceChildren(frag);
}

// ---------- Data ----------
async function loadCurrent() {
  const token = ++loadToken;
  if (!selectedId) {
    current = null;
    renderMain();
    return;
  }
  const pl = await api.playlistGet(selectedId);
  if (token !== loadToken) return; // another playlist was selected meanwhile
  current = pl;
  renderMain();
}

async function refresh() {
  lists = await api.playlistsList();
  if (!lists.some((l) => l.id === selectedId)) selectedId = lists.length ? lists[0].id : null;
  renderSide();
  await loadCurrent();
}

function select(id) {
  if (id === selectedId) return;
  selectedId = id;
  renderSide();
  loadCurrent();
}

// ---------- Buttons ----------
$('pl-new').innerHTML = icons.plus;
$('pl-new').onclick = async () => {
  const id = await api.playlistNew(); // asks for the name
  if (id) {
    selectedId = id;
    await refresh();
  }
};
$('pl-play').onclick = () => {
  api.playlistPlay({ id: selectedId, mode: 'play' });
  flashButton($('pl-play'), 'Playing');
};
$('pl-shuffle').onclick = () => {
  api.playlistPlay({ id: selectedId, mode: 'shuffle' });
  flashButton($('pl-shuffle'), 'Shuffling');
};
$('pl-queue').onclick = () => {
  api.playlistPlay({ id: selectedId, mode: 'queue' });
  flashButton($('pl-queue'), 'Added \u2713');
};
$('pl-rename').onclick = () => api.playlistRename(selectedId);
$('pl-delete').onclick = () => api.playlistDelete(selectedId);

api.onPlaylists(() => refresh()); // created, renamed, deleted, songs added or removed
keepFocusOffButtons();

function moveSelection(delta) {
  const i = lists.findIndex((l) => l.id === selectedId);
  const next = lists[Math.max(0, Math.min(lists.length - 1, i < 0 ? 0 : i + delta))];
  if (next) select(next.id);
}

document.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.code === 'KeyN') {
    $('pl-new').click();
    e.preventDefault();
    return;
  }
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  switch (e.code) {
    case 'Enter':
      if (!e.repeat) $('pl-play').click();
      break;
    case 'KeyS':
      if (!e.repeat) $('pl-shuffle').click();
      break;
    case 'KeyQ':
      if (!e.repeat) $('pl-queue').click();
      break;
    case 'F2':
      $('pl-rename').click();
      break;
    case 'Delete':
      if (!e.repeat) $('pl-delete').click();
      break;
    case 'ArrowDown':
      moveSelection(1);
      break;
    case 'ArrowUp':
      moveSelection(-1);
      break;
    case 'Escape':
      api.closeWindow();
      break;
    default:
      return;
  }
  e.preventDefault();
});
await refresh();
