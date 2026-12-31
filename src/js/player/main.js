// Player window: wires the pieces together (library list, search, playback order, audio) and handles the
// keyboard, the playlist notifications, the metadata editor coordination and the mini-player commands.
import { api, bumpCover } from '../api.js';
import { toast } from '../util.js';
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
  getCollection,
} from './library.js';
import { initSearch, handleSearchKey, onViewChanged as searchViewChanged } from './search.js';
import { initColumns } from './columns.js';
import {
  initCollections,
  refresh as refreshCollections,
  closeCollection,
  reopenCollection,
  gridShown,
} from './collections.js';
import {
  initOrder,
  play,
  playFromHere,
  step,
  toggleShuffle,
  cycleLoop,
  enqueue,
  clearQueue,
  resetOrder,
  refreshQueued,
} from './order.js';
import { menuKeys, PLAYER_KEYS } from '../menukeys.js';

menuKeys(PLAYER_KEYS);

const $ = (id) => document.getElementById(id);

// Playing a song of the list: in an opened album or playlist the rest of it follows (replacing the queue), otherwise just that song
const playFromList = (i) => (getCollection() ? playFromHere(i) : play(i));

// ---------- Playlist notifications ----------
// A short message in the library header, shown when a playlist gains songs or is created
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

  // Albums / Playlists view with nothing opened: no song list is on screen, so its keys do nothing
  if (gridShown() && ['ArrowDown', 'ArrowUp', 'Home', 'End', 'Enter', 'KeyQ'].includes(e.code)) return;

  const selected = getSelected();
  switch (e.code) {
    case 'Escape': // back from an opened album / playlist
      if (!closeCollection()) return;
      break;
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
      if (!e.repeat && selected >= 0) playFromList(selected);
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
        else if (selected >= 0 && !gridShown()) playFromList(selected);
      }
      break;
    default:
      return;
  }
  e.preventDefault();
});

// ---------- Mouse ----------
// The back button of the mouse (button 3) goes back from an opened album or playlist, like Esc; the forward button (4)
// opens it again. Both are kept away from the web view (it would try to navigate in its history).
document.addEventListener('mousedown', (e) => {
  if (e.button === 3 || e.button === 4) e.preventDefault();
});
document.addEventListener('mouseup', (e) => {
  if (e.button === 3) closeCollection();
  else if (e.button === 4) reopenCollection();
  else return;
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

// Help > Check for updates: the app gives the GitHub address, this page asks and reports the tag of the latest release
api.onUpdateCheck(async ({ url }) => {
  let tag = null;
  let error = null;
  try {
    const response = await fetch(url, { headers: { Accept: 'application/vnd.github+json' } });
    if (response.status === 404) error = 'No release has been published yet.';
    else if (!response.ok) error = `GitHub answered with error ${response.status}.`;
    else tag = (await response.json()).tag_name ?? null;
  } catch {
    error = 'GitHub could not be reached. Check the internet connection.';
  }
  api.updateReport(tag, error);
});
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
initColumns();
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
initCollections();
initLibrary({
  onPlay: playFromList,
  onReset: resetOrder,
  onSourceChanged: clearQueue,
  onViewChanged: (view) => {
    searchViewChanged(view);
    refreshCollections(); // the Albums / Playlists cards
  },
});
