// The audio element and everything around it: transport controls, seek bar, volume, the header and the
// details of the current song, and the bridge to the mini-player. Which song plays next is decided in order.js.
import { api, mediaUrl, coverUrl } from '../api.js';
import { fmt, el, showCover, sideItems, keepFocusOffButtons } from '../util.js';
import { initAudio, setVolume, resumeAudio, startVisualizer } from './visualizer.js';
import { icons } from '../icons.js';

const $ = (id) => document.getElementById(id);
const clamp01 = (n) => Math.max(0, Math.min(1, n));

const audio = new Audio();
audio.crossOrigin = 'anonymous'; // the app serves audio with CORS headers: needed for the analyser

let handlers = {}; // set by initPlayer: onEnded, onPrev, onNext, onShuffle, onLoop, onDuration
let currentTrack = null,
  currentPath = null;
let metaDuration = 0; // length from the tags
let loadId = 0; // identifies the latest loadTrack call (a newer one cancels the older)
let dragging = false; // the seek bar is being dragged
let modes = { shuffle: false, loop: 'off' };

// Some opus files report no duration to the browser: fall back to the tag value
const duration = () => (isFinite(audio.duration) && audio.duration > 0 ? audio.duration : metaDuration);

export const hasTrack = () => !!audio.src;

// Tells the app whether a song is really playing, so it can keep the computer awake
let reportedPlaying = false;
function reportPlaying() {
  const playing = hasTrack() && !audio.paused && !audio.ended && !audio.error;
  if (playing === reportedPlaying) return;
  reportedPlaying = playing;
  api.setPlaying(playing);
}

// The aside is shown by a song and can be hidden with its close button, but only while nothing plays
const isPlaying = () => hasTrack() && !audio.paused && !audio.ended && !audio.error;
const syncClose = () => ($('player-close').hidden = isPlaying());
function showPlayer() {
  $('player').hidden = false;
  $('app').classList.add('has-player');
  syncClose();
}
function hidePlayer() {
  if (isPlaying()) return;
  $('player').hidden = true;
  $('app').classList.remove('has-player');
}

// ---------- Volume (remembered between runs) ----------
const VOL_KEY = 'kyoku.volume';
let volume = 1,
  muted = false; // volume: slider position 0..1

function applyVolume() {
  const silent = muted || volume === 0;
  setVolume(muted ? 0 : volume * volume); // squared curve: finer control at low volume
  $('vol').value = Math.round(volume * 100);
  $('vol').classList.toggle('muted', silent);
  $('mute').innerHTML = silent ? icons.volumeOff : icons.volume;
  $('mute').title = muted ? 'Unmute (M)' : 'Mute (M)';
  $('vol-pct').textContent = `${Math.round(volume * 100)}%`;
  $('vol-pct').classList.toggle('muted', silent);
  try {
    localStorage.setItem(VOL_KEY, JSON.stringify({ volume, muted }));
  } catch {
    /* storage unavailable */
  }
  publishStatus(true);
}

// Volume command from the mini-player
export function setVolumeState({ volume: v }) {
  if (typeof v === 'number' && isFinite(v)) volume = clamp01(v);
  if (volume > 0) muted = false; // moving the slider unmutes
  applyVolume();
}

export function changeVolume(delta) {
  if (!isFinite(delta)) return;
  volume = clamp01(Math.round((volume + delta) * 100) / 100);
  if (volume > 0) muted = false;
  applyVolume();
}

export function toggleMute() {
  if (volume === 0) {
    volume = 0.5;
    muted = false;
  } // nothing to unmute at 0: bring the sound back
  else muted = !muted;
  applyVolume();
}

// ---------- Mini-player bridge (the window opened when this window is closed in background mode) ----------
// While it is open the app asks us to publish what it shows; its commands come back through main.js.
let miniActive = false,
  lastStatus = 0;

function publishTrack() {
  if (!miniActive) return;
  const t = currentTrack;
  api.miniTrack(
    t
      ? {
          title: t.title,
          artist: t.artist,
          album: t.album,
          genre: t.genre,
          track: t.track,
          year: t.year,
          duration: duration(),
        }
      : null,
  );
}

function publishCover() {
  if (miniActive) api.miniCover(currentPath ? coverUrl(currentPath) : null);
}

function publishStatus(force = false) {
  // position updates are limited to 4 per second
  if (!miniActive) return;
  const now = Date.now();
  if (!force && now - lastStatus < 250) return;
  lastStatus = now;
  api.miniStatus({
    playing: hasTrack() && !audio.paused,
    time: audio.currentTime || 0,
    dur: duration(),
    shuffle: modes.shuffle,
    loop: modes.loop,
    volume,
    muted,
  });
}

export function setMiniActive(on) {
  miniActive = !!on;
  if (miniActive) {
    publishTrack();
    publishCover();
    publishStatus(true);
  }
}

// ---------- Details of the current song ----------
// The list under the controls. Empty tags are not sent by the app.
async function showDetails(file, id) {
  let sections = [];
  try {
    sections = await api.getDetails(file);
  } catch {
    /* the song is shown without details */
  }
  if (id !== loadId) return;
  const frag = document.createDocumentFragment();
  for (const s of sections) {
    frag.appendChild(el('div', 'd-title', s.title));
    for (const r of s.rows) {
      const row = el('div', 'd-row');
      row.append(el('div', 'd-key', r.label), el('div', 'd-val', r.value));
      frag.appendChild(row);
    }
  }
  $('details').replaceChildren(frag);
}

export function toggleDetails() {
  // accordion, closed by default
  const open = $('details').hidden;
  $('details').hidden = !open;
  $('details-toggle').setAttribute('aria-expanded', String(open));
  $('details-toggle').title = open ? 'Hide details (D)' : 'Show details (D)';
}

// ---------- Controls ----------
export function toggle() {
  if (!hasTrack()) return;
  if (audio.paused) audio.play().catch(() => {});
  else audio.pause();
}

export function seekBy(seconds) {
  const d = duration();
  if (hasTrack() && d && isFinite(seconds)) audio.currentTime = Math.max(0, Math.min(d, audio.currentTime + seconds));
}

export function seekFraction(fraction) {
  const d = duration();
  if (hasTrack() && d && isFinite(fraction)) audio.currentTime = clamp01(fraction) * d;
}

// Reflects the shuffle / repeat state (loop: 'off' | 'all' | 'one') in the buttons
export function setModes({ shuffle, loop }) {
  modes = { shuffle, loop };
  publishStatus(true);
  $('shuffle').classList.toggle('on', shuffle);
  $('shuffle').title = `Shuffle: ${shuffle ? 'on' : 'off'} (S)`;
  $('loop').classList.toggle('on', loop !== 'off');
  $('loop').innerHTML = loop === 'one' ? icons.loopOne : icons.loop;
  $('loop').title = `Repeat: ${loop} (L)`;
  audio.loop = loop === 'one'; // native gapless repeat of the current track
}

// Lets go of the file while its tags are rewritten. Returns what is needed to continue later.
export function release(file) {
  if (!hasTrack() || currentPath !== file) return null;
  const state = { path: file, time: audio.currentTime, wasPlaying: !audio.paused };
  audio.pause();
  audio.removeAttribute('src');
  audio.load();
  syncClose();
  return state;
}

export function initPlayer(h) {
  handlers = h;
  $('prev').innerHTML = icons.prev;
  $('toggle').innerHTML = icons.pause;
  $('next').innerHTML = icons.next;
  $('shuffle').innerHTML = icons.shuffle;
  $('loop').innerHTML = icons.loop;
  $('details-chevron').innerHTML = icons.chevron;

  initAudio(audio);
  try {
    ({ volume = 1, muted = false } = JSON.parse(localStorage.getItem(VOL_KEY)) || {});
  } catch {
    /* defaults */
  }
  applyVolume();
  $('mute').onclick = toggleMute;
  $('vol').oninput = () => {
    volume = $('vol').value / 100;
    if (volume > 0) muted = false;
    applyVolume();
  };
  $('vol').addEventListener('change', () => $('vol').blur());

  $('player-close').innerHTML = icons.close;
  $('player-close').onclick = hidePlayer;
  $('toggle').onclick = toggle;
  $('details-toggle').onclick = toggleDetails;
  $('prev').onclick = () => handlers.onPrev();
  $('next').onclick = () => handlers.onNext();
  $('shuffle').onclick = () => handlers.onShuffle();
  $('loop').onclick = () => handlers.onLoop();

  const seek = $('seek');
  seek.addEventListener('pointerdown', () => (dragging = true));
  seek.addEventListener('pointercancel', () => (dragging = false));
  seek.addEventListener('input', () => {
    $('cur').textContent = fmt((seek.value / 1000) * duration()); // preview while dragging
  });
  seek.addEventListener('change', () => {
    const d = duration();
    if (d) audio.currentTime = (seek.value / 1000) * d;
    dragging = false;
    seek.blur();
  });

  audio.onplay = () => {
    showPlayer(); // also when a paused song is resumed after the aside was hidden
    $('toggle').innerHTML = icons.pause;
    $('toggle').title = 'Pause (Space)';
    publishStatus(true);
    reportPlaying();
  };
  audio.onpause = () => {
    syncClose();
    $('toggle').innerHTML = icons.play;
    $('toggle').title = 'Play (Space)';
    publishStatus(true);
    reportPlaying();
  };
  audio.onerror = reportPlaying;
  audio.onended = () => {
    syncClose();
    reportPlaying();
    handlers.onEnded();
  };
  audio.ondurationchange = audio.onloadedmetadata = () => {
    $('dur').textContent = fmt(duration());
    if (currentTrack) $('meta-side').replaceChildren(...sideItems(currentTrack, duration()));
    publishTrack();
    publishStatus(true);
    // lets the list fill in a missing duration once the browser knows it
    if (currentPath && isFinite(audio.duration) && audio.duration > 0) handlers.onDuration(currentPath, audio.duration);
  };
  audio.ontimeupdate = () => {
    publishStatus();
    if (dragging) return;
    $('cur').textContent = fmt(audio.currentTime);
    const d = duration();
    if (d) $('seek').value = (audio.currentTime / d) * 1000;
  };

  keepFocusOffButtons(); // last: it must see every button of the page
}

// Loads a song and (by default) starts it. startAt / autoplay are used to continue after a metadata edit.
export async function loadTrack(track, { startAt = 0, autoplay = true } = {}) {
  const id = ++loadId;
  currentPath = track.path;
  currentTrack = track;
  metaDuration = track.duration;
  showPlayer();
  $('title').textContent = track.title;
  $('artist').textContent = track.artist;
  $('meta-side').replaceChildren(...sideItems(track, track.duration));
  publishTrack();
  publishCover();
  $('cur').textContent = '0:00';
  $('dur').textContent = fmt(track.duration);
  $('seek').value = 0;
  showCover($('cover'), coverUrl(track.path));
  $('details').replaceChildren();
  showDetails(track.path, id);

  audio.src = mediaUrl(track.path);
  if (startAt)
    audio.addEventListener(
      'loadedmetadata',
      () => {
        audio.currentTime = startAt;
      },
      { once: true },
    );
  if (autoplay) {
    resumeAudio();
    try {
      await audio.play();
    } catch {
      /* interrupted by a newer track */
    }
    try {
      startVisualizer($('viz'));
    } catch (e) {
      console.error(e);
    }
  }
}
