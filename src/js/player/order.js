// Which song plays next: the queue, shuffle, repeat and the history for Previous.
// The audio itself lives in audio.js; the list and the selection in library.js.
import { api } from '../api.js';
import { toast } from '../util.js';
import { loadTrack, setModes } from './audio.js';
import { getTrack, getView, indexOfPath, trackIndexByPath, select, setPlayingIndex } from './library.js';

const $ = (id) => document.getElementById(id);

// Queue (temporary, memory only): queued songs play before the normal order. Afterwards playback continues
// after `anchor`, the last song played from the list (not from the queue).
let queue = []; // snapshots: { path, title, artist, duration }
let playing = -1,
  anchor = -1,
  playingFromQueue = false;

let shuffle = false,
  loop = 'off'; // loop: off | all | one. Shuffle and repeat exclude each other.
const played = new Set(); // songs already played in the current shuffle round
let run = false; // a playlist or album is playing (its songs are in the queue): when they are over, playback stops
const history = []; // previously played songs { i, queued }, for Previous (shuffle, and playlists / the queue)

const snap = (t) => ({ path: t.path, title: t.title, artist: t.artist, duration: t.duration });

// ---------- Playing ----------
export function play(i, fromHistory = false, fromQueue = false) {
  if (!getTrack(i)) return;
  if (!fromHistory && playing >= 0 && playing !== i) {
    history.push({ i: playing, queued: playingFromQueue });
    if (history.length > 200) history.shift();
  }
  playing = i;
  playingFromQueue = fromQueue;
  if (!fromQueue) {
    anchor = i;
    run = false; // a song of the plain list: the list goes on after it
  }
  if (shuffle) played.add(i);
  setPlayingIndex(i);
  select(i);
  $('app').classList.add('has-player');
  loadTrack(getTrack(i));
}

// Shuffle is endless: when every song has been played, a new round starts
function pickRandom() {
  const view = getView();
  const rand = (list) => list[Math.floor(Math.random() * list.length)];
  const pool = view.filter((i) => i !== playing && !played.has(i));
  if (pool.length) return rand(pool);
  played.clear();
  if (playing >= 0) played.add(playing);
  return rand(view.filter((i) => i !== playing));
}

// Next/previous follow the current order (filter + sort); queued songs come first
// A song clicked in an opened album or playlist: the queue is replaced by the songs after it (in the order shown)
// and it starts. Counted as played from the queue, so the album or playlist is not repeated when the queue ends.
export function playFromHere(i) {
  const shown = getView();
  const at = shown.indexOf(i);
  if (at < 0) return play(i);
  queue = shown.slice(at + 1).map((j) => snap(getTrack(j)));
  syncQueue();
  run = true;
  play(i, false, true);
}

export function step(delta) {
  if (delta > 0) {
    const queued = dequeueNext();
    if (queued !== undefined) {
      play(queued, false, true);
      return;
    }
  }
  if (playing < 0) return;
  if (delta > 0 && run && playingFromQueue) return; // the playlist or album is over: nothing plays next
  if (delta < 0 && playingFromQueue) {
    // A playlist (or the queue) is playing: Previous is the song played before. The song we leave goes back to the
    // front of the queue, so Next plays it again.
    const prev = history.pop();
    if (prev !== undefined) {
      queue.unshift(snap(getTrack(playing)));
      syncQueue();
      play(prev.i, true, prev.queued);
      return;
    }
    if (anchor >= 0) {
      play(anchor); // nothing before: back to the interrupted song
      return;
    }
  }
  if (shuffle) {
    if (delta > 0) {
      const next = pickRandom();
      if (next !== undefined) play(next);
    } else {
      const prev = history.pop();
      if (prev !== undefined) play(prev.i, true, prev.queued);
    }
    return;
  }
  const view = getView();
  const base = anchor >= 0 ? anchor : playing;
  const pos = view.indexOf(base);
  let next = pos >= 0 ? view[pos + delta] : base + delta;
  if (next === undefined && loop === 'all' && view.length) next = delta > 0 ? view[0] : view[view.length - 1];
  if (next !== undefined) play(next);
}

export function toggleShuffle() {
  shuffle = !shuffle;
  if (shuffle) loop = 'off';
  played.clear();
  if (shuffle && playing >= 0) played.add(playing);
  setModes({ shuffle, loop });
}

export function cycleLoop() {
  loop = loop === 'off' ? 'all' : loop === 'all' ? 'one' : 'off';
  if (loop !== 'off') {
    shuffle = false;
    played.clear();
  }
  setModes({ shuffle, loop });
}

// The library is being reloaded: nothing is playing from the list any more
export function resetOrder() {
  playing = anchor = -1;
  playingFromQueue = false;
  run = false;
  played.clear();
  history.length = 0;
}

// ---------- Queue ----------
function syncQueue() {
  api.queueSync(queue); // the Queue window and the View menu mirror this list
  $('queue-count').hidden = !queue.length;
  $('queue-count').textContent = `Queue: ${queue.length}`;
}

export function clearQueue() {
  queue = [];
  syncQueue();
}

export function enqueue(i) {
  if (!getTrack(i)) return;
  queue.push(snap(getTrack(i)));
  syncQueue();
  toast(`Added to queue: ${getTrack(i).title}`);
}

// Track index of the next queued song that still exists in the library
function dequeueNext() {
  let found;
  while (queue.length && found === undefined) {
    const idx = indexOfPath(queue.shift().path);
    if (idx >= 0) found = idx;
  }
  syncQueue();
  return found;
}

// A queued song was edited: its snapshot follows
export function refreshQueued(path, track) {
  let changed = false;
  for (const q of queue)
    if (q.path === path) {
      Object.assign(q, snap(track));
      changed = true;
    }
  if (changed) syncQueue();
}

// Playing a playlist puts its songs in the queue: mode 'play' replaces the queue and starts,
// 'shuffle' does the same in random order, 'queue' only appends.
export function playPaths(paths, mode) {
  const byPath = trackIndexByPath();
  const items = paths.map((p) => byPath.get(p)).filter((i) => i !== undefined);
  if (!items.length) return;
  if (mode === 'shuffle') {
    for (let n = items.length - 1; n > 0; n--) {
      // Fisher-Yates
      const k = Math.floor(Math.random() * (n + 1));
      [items[n], items[k]] = [items[k], items[n]];
    }
  }
  if (mode !== 'queue') {
    queue = [];
    run = true;
  }
  for (const i of items) queue.push(snap(getTrack(i)));
  if (mode === 'queue') {
    syncQueue();
    toast(`Added ${items.length} ${items.length === 1 ? 'song' : 'songs'} to queue`);
    return;
  }
  const first = dequeueNext(); // also syncs the queue
  if (first !== undefined) play(first, false, true);
}

export function initOrder() {
  api.onQueueAdd(({ path }) => enqueue(indexOfPath(path)));
  api.onQueueCommand(({ type, index }) => {
    // sent by the Queue window
    const valid = Number.isInteger(index) && index >= 0 && index < queue.length;
    if (type === 'clear') queue = [];
    else if (type === 'remove' && valid) queue.splice(index, 1);
    else if (type === 'play' && valid) {
      const [item] = queue.splice(index, 1);
      syncQueue();
      const idx = indexOfPath(item.path);
      if (idx >= 0) play(idx, false, true);
      return;
    }
    syncQueue();
  });
  api.onPlaylistPlay(({ paths, mode }) => playPaths(paths, mode));
  $('queue-count').onclick = () => api.openQueue();
  setModes({ shuffle, loop });
}
