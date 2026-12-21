// Player window: wires the pieces together (library list, search, playback order, audio) and handles the
// keyboard, the playlist notifications, the metadata editor coordination and the mini-player commands.
import { api, bumpCover } from '../api.js';
import {
  initPlayer,
  loadTrack,
  toggle,
  toggleMute,
  toggleDetails,
  seekBy,
  changeVolume,
  setVolumeState,
  seekFraction,
  setMiniActive,
  hasTrack,
  release,
} from './audio.js';
import {
  initLibrary,
  getSelected,
  indexOfPath,
  replaceTrack,
  fillDuration,
  move,
  selectFirst,
  selectLast,
} from './library.js';
import { initSearch, handleSearchKey, onViewChanged } from './search.js';
import {
  initOrder,
  play,
  step,
  toggleShuffle,
  cycleLoop,
  enqueue,
  clearQueue,
  resetOrder,
  refreshQueued,
} from './order.js';

const $ = (id) => document.getElementById(id);

// ---------- Playlist notifications ----------
// A short message in the library header, shown when a playlist gains songs or is created
let toastTimer = 0;
function toast(text) {
  $('toast').textContent = text;
  $('toast').hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    $('toast').hidden = true;
  }, 3500);
}

let knownPlaylists = null; // id -> { name, count }
function toastPlaylistChanges(list) {
  const next = new Map(list.map((l) => [l.id, l]));
  if (knownPlaylists) {
    for (const [id, l] of next) {
      const old = knownPlaylists.get(id);
      if (!old)
        toast(`Created playlist "${l.name}"${l.count ? ` with ${l.count} ${l.count === 1 ? 'song' : 'songs'}` : ''}`);
      else if (l.count > old.count) toast(`Added to "${l.name}"`);
    }
  }
  knownPlaylists = next;
}

// ---------- Keyboard ----------
document.addEventListener('keydown', (e) => {
  if (handleSearchKey(e)) return;
  if (e.ctrlKey || e.metaKey || e.altKey) return;

  const selected = getSelected();
  switch (e.code) {
    case 'ArrowDown':
      move(1);
      break;
    case 'ArrowUp':
      move(-1);
      break;
    case 'Home':
      selectFirst();
      break;
    case 'End':
      selectLast();
      break;
    case 'Enter':
      if (!e.repeat && selected >= 0) play(selected);
      break;
    case 'KeyS':
      if (!e.repeat) toggleShuffle();
      break;
    case 'KeyL':
      if (!e.repeat) cycleLoop();
      break;
    case 'KeyM':
      if (!e.repeat) toggleMute();
      break;
    case 'KeyN':
      if (!e.repeat) step(1);
      break;
    case 'KeyQ':
      if (!e.repeat && selected >= 0) enqueue(selected);
      break;
    case 'KeyP':
      if (!e.repeat) step(-1);
      break;
    case 'KeyD':
      if (!e.repeat) toggleDetails();
      break;
    case 'ArrowLeft':
      seekBy(-5);
      break;
    case 'ArrowRight':
      seekBy(5);
      break;
    case 'Minus':
    case 'NumpadSubtract':
      changeVolume(-0.05);
      break;
    case 'Equal':
    case 'NumpadAdd':
      changeVolume(0.05);
      break;
    case 'Space':
      if (!e.repeat) {
        if (hasTrack()) toggle();
        else if (selected >= 0) play(selected);
      }
      break;
    default:
      return;
  }
  e.preventDefault();
});

// ---------- Metadata editor coordination ----------
// While a file's tags are rewritten the player lets go of it, then continues from the same position
let released = null;
api.onRelease(({ path }) => {
  released = release(path);
});
api.onTrackUpdated(({ path, track }) => {
  bumpCover(path);
  refreshQueued(path, track);
  const i = indexOfPath(path);
  if (i >= 0) replaceTrack(i, track);
  if (released && released.path === path) loadTrack(track, { startAt: released.time, autoplay: released.wasPlaying });
  released = null;
});

// ---------- Mini-player (opens when this window is closed in background mode) ----------
// It shows what the player publishes (while it is open) and sends commands back
api.onMiniActive(setMiniActive);
api.onPlayerCommand(({ type, value }) => {
  switch (type) {
    case 'toggle':
      toggle();
      break;
    case 'prev':
      step(-1);
      break;
    case 'next':
      step(1);
      break;
    case 'shuffle':
      toggleShuffle();
      break;
    case 'loop':
      cycleLoop();
      break;
    case 'seek':
      seekFraction(value);
      break;
    case 'seekBy':
      seekBy(value);
      break;
    case 'volume':
      setVolumeState({ volume: value });
      break;
    case 'volumeBy':
      changeVolume(value);
      break;
    case 'mute':
      toggleMute();
      break;
  }
});

// ---------- Boot ----------
initSearch();
initPlayer({
  // after the other controls: it takes the keyboard focus off every button
  onEnded: () => step(1),
  onNext: () => step(1),
  onPrev: () => step(-1),
  onShuffle: toggleShuffle,
  onLoop: cycleLoop,
  onDuration: fillDuration, // fills in a duration the tag scan could not provide
});
initOrder();
api.playlistsList().then(toastPlaylistChanges);
api.onPlaylists(toastPlaylistChanges);
initLibrary({
  onPlay: play,
  onReset: resetOrder,
  onSourceChanged: clearQueue,
  onViewChanged,
});
