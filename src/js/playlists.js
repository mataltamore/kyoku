// Playlists window: playlist names on the left, the songs of the selected playlist on the right.
// Everything is stored by the app and played by the player window; this page only shows it and sends commands.
// Playlists (left) and songs (right) can be dragged with the mouse to change their order (pointer events: HTML5
// drag and drop does not work reliably in the Windows web view).
import { api, coverUrl } from './api.js';
import { fmt, el, keepFocusOffButtons, showCover, flashButton } from './util.js';
import { icons } from './icons.js';
import { menuKeys, HELPER_KEYS } from './menukeys.js';

menuKeys(HELPER_KEYS);

const $ = (id) => document.getElementById(id);
let lists = []; // [{ id, name, count, first }] (first = path of the first song)
let current = null; // { id, name, tracks: [{ path, title, artist, duration, missing }] }
let selectedId = null;
let loadToken = 0;

// ---------- Left: playlist names ----------
function renderSide() {
  cancelDrag(); // the rows are about to be replaced
  if (!lists.length) {
    $('pl-list').replaceChildren(
      el('div', 'pl-none', 'No playlists yet. Use + to create one, or right click a song > Add to playlist.'),
    );
    return;
  }
  const frag = document.createDocumentFragment();
  lists.forEach((l, i) => {
    const row = el('div', 'pl-item' + (l.id === selectedId ? ' selected' : ''));
    row.title = `${l.name}\nDrag to change the order`;
    const cover = el('div', 'r-cover pl-cover');
    showCover(cover, l.first ? coverUrl(l.first) : ''); // the cover of the first song (the vinyl without one)
    row.append(cover, el('span', 'pl-name', l.name), el('span', 'pl-count', l.count));
    row.onclick = () => select(l.id);
    row.onpointerdown = (e) => startDrag(e, row, i, $('pl-list'), dropPlaylist);
    frag.appendChild(row);
  });
  $('pl-list').replaceChildren(frag);
}

// ---------- Right: songs ----------
function renderMain() {
  cancelDrag(); // the rows are about to be replaced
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
      ? 'Not found in the current library (outside the source folder or deleted). Drag to change the order'
      : 'Double click to play from here. Drag to change the order';
    if (!t.missing) row.ondblclick = () => api.playlistPlay({ id: current.id, start: i, mode: 'play' });
    row.onpointerdown = (e) => startDrag(e, row, i, $('pl-songs'), dropSong);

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

// ---------- Drag to reorder ----------
// Press a row and move the mouse: the row follows the pointer, the rows it passes shift out of the way, and
// releasing drops it at the new position (`onDrop(from, to)`). Escape (or losing the pointer) cancels. A plain click or double click
// never starts a drag: the pointer has to move a few pixels first.
const DRAG_THRESHOLD = 5; // px
const EDGE = 44; // px from the top or bottom of the list where it starts to scroll
let drag = null;

function startDrag(e, row, index, box, onDrop) {
  if (e.button !== 0 || e.target.closest('.pls-remove') || drag) return;
  drag = {
    row,
    box,
    onDrop,
    from: index,
    to: index,
    startX: e.clientX,
    startY: e.clientY,
    y: e.clientY,
    active: false,
  };
  document.addEventListener('pointermove', onDragMove);
  document.addEventListener('pointerup', endDrag);
  document.addEventListener('pointercancel', cancelDrag);
  window.addEventListener('blur', cancelDrag);
}

function onDragMove(e) {
  if (!drag) return;
  drag.y = e.clientY;
  if (!drag.active) {
    if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < DRAG_THRESHOLD) return;
    beginDragging();
  }
  e.preventDefault();
  positionDrag();
}

function beginDragging() {
  const box = drag.box;
  const rows = [...box.children];
  drag.active = true;
  drag.rows = rows;
  drag.startScroll = box.scrollTop;
  drag.height = drag.row.offsetHeight;
  // middle of every row in list coordinates (they do not change while dragging: rows only move with transforms)
  drag.mids = rows.map((r) => r.offsetTop + r.offsetHeight / 2);
  drag.scrollTimer = requestAnimationFrame(autoScroll);
  document.body.classList.add('pl-dragging');
  drag.row.classList.add('dragging');
  for (const r of rows) if (r !== drag.row) r.classList.add('shifting');
}

// Moves the dragged row with the pointer and shifts the rows between its old and its new position
function positionDrag() {
  const box = drag.box;
  const dy = drag.y - drag.startY + (box.scrollTop - drag.startScroll);
  drag.row.style.transform = `translateY(${dy}px)`;

  const center = drag.mids[drag.from] + dy;
  let to = 0; // the final position = how many other rows lie above the dragged row's middle
  drag.mids.forEach((mid, i) => {
    if (i !== drag.from && mid < center) to++;
  });
  drag.to = to;

  drag.rows.forEach((r, i) => {
    if (i === drag.from) return;
    let shift = 0;
    if (drag.from < to && i > drag.from && i <= to) shift = -drag.height;
    if (drag.from > to && i >= to && i < drag.from) shift = drag.height;
    r.style.transform = shift ? `translateY(${shift}px)` : '';
  });
}

// Scrolls the list while the pointer is near its top or bottom edge
function autoScroll() {
  if (!drag?.active) return;
  const box = drag.box;
  const rect = box.getBoundingClientRect();
  let speed = 0;
  if (drag.y < rect.top + EDGE) speed = -Math.ceil(((rect.top + EDGE - drag.y) / EDGE) * 14);
  else if (drag.y > rect.bottom - EDGE) speed = Math.ceil(((drag.y - (rect.bottom - EDGE)) / EDGE) * 14);
  if (speed) {
    const before = box.scrollTop;
    box.scrollTop += speed;
    if (box.scrollTop !== before) positionDrag();
  }
  drag.scrollTimer = requestAnimationFrame(autoScroll);
}

function finishDrag() {
  document.removeEventListener('pointermove', onDragMove);
  document.removeEventListener('pointerup', endDrag);
  document.removeEventListener('pointercancel', cancelDrag);
  window.removeEventListener('blur', cancelDrag);
  document.body.classList.remove('pl-dragging');
  if (drag?.active) {
    cancelAnimationFrame(drag.scrollTimer);
    for (const r of drag.rows) {
      r.classList.remove('dragging', 'shifting');
      r.style.transform = '';
    }
  }
  const done = drag;
  drag = null;
  if (done?.active) {
    // the click that follows the release must not select or play the row that was just dropped
    const swallow = (e) => e.stopPropagation();
    document.addEventListener('click', swallow, { capture: true, once: true });
    setTimeout(() => document.removeEventListener('click', swallow, { capture: true }), 0);
  }
  return done;
}

function cancelDrag() {
  if (drag) finishDrag();
}

function endDrag() {
  const done = finishDrag();
  if (done?.active && done.to !== done.from) done.onDrop(done.from, done.to);
}

// Both show the new order at once; the app saves it and tells every window (the lists are then reloaded)
function dropSong(from, to) {
  if (!current) return;
  const [moved] = current.tracks.splice(from, 1);
  current.tracks.splice(to, 0, moved);
  renderMain();
  api.playlistMoveSong(current.id, from, to);
}

function dropPlaylist(from, to) {
  const [moved] = lists.splice(from, 1);
  lists.splice(to, 0, moved);
  renderSide();
  api.playlistMove(from, to);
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
  lists.forEach((l, i) => $('pl-list').children[i]?.classList.toggle('selected', l.id === id));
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
      if (drag)
        cancelDrag(); // Escape while dragging only cancels the move
      else api.closeWindow();
      break;
    default:
      return;
  }
  e.preventDefault();
});
await refresh();
