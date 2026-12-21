// Mini-player window (opens when the player window is closed in background mode): shows what the player window
// publishes and sends commands back. Its open button brings the player window back.
import { api } from './api.js';
import { fmt, showCover, sideItems, keepFocusOffButtons } from './util.js';
import { icons } from './icons.js';

const $ = (id) => document.getElementById(id);
const send = (cmd) => api.miniCommand(cmd);
let hasTrack = false,
  seeking = false,
  adjustingVolume = false;
let currentVolume = 1,
  currentMuted = false,
  currentDur = 0;

// ---------- static icons ----------
$('m-shuffle').innerHTML = icons.shuffle;
$('m-prev').innerHTML = icons.prev;
$('m-toggle').innerHTML = icons.play;
$('m-next').innerHTML = icons.next;
$('m-loop').innerHTML = icons.loop;
$('m-mute').innerHTML = icons.volume;
$('mini-open').innerHTML = icons.expand;
$('mini-close').innerHTML = icons.close;
showCover($('mini-cover'), null);

// ---------- what the player publishes ----------
function setTrack(t) {
  hasTrack = !!t;
  if (!t) showCover($('mini-cover'), null); // with a song, its cover arrives separately (setCover)
  $('mini-title').textContent = $('mini-title').title = t ? t.title : 'Nothing playing';
  $('mini-artist').textContent = t ? t.artist : '';
  $('mini-side').replaceChildren(...(t ? sideItems(t, t.duration) : []));
  if (!t)
    setStatus({
      playing: false,
      time: 0,
      dur: 0,
      shuffle: false,
      loop: 'off',
      volume: currentVolume,
      muted: currentMuted,
    });
}

function setCover(url) {
  showCover($('mini-cover'), url);
}

function setStatus(s) {
  currentDur = s.dur;
  $('mini-eq').classList.toggle('playing', s.playing);
  $('mini-state-text').textContent = s.playing ? 'Playing' : hasTrack ? 'Paused' : 'Nothing playing';
  $('m-toggle').innerHTML = s.playing ? icons.pause : icons.play;
  $('m-toggle').title = s.playing ? 'Pause (Space)' : 'Play (Space)';
  $('mini-eq').parentElement.title = s.playing ? 'Playing' : 'Paused';

  $('m-shuffle').classList.toggle('on', s.shuffle);
  $('m-loop').classList.toggle('on', s.loop !== 'off');
  $('m-loop').innerHTML = s.loop === 'one' ? icons.loopOne : icons.loop;
  $('m-shuffle').title = `Shuffle: ${s.shuffle ? 'on' : 'off'} (S)`;
  $('m-loop').title = `Repeat: ${s.loop} (L)`;

  $('mini-dur').textContent = fmt(s.dur);
  if (!seeking) {
    $('mini-cur').textContent = fmt(s.time);
    $('mini-seekbar').value = s.dur > 0 ? (s.time / s.dur) * 1000 : 0;
  }

  currentVolume = s.volume;
  currentMuted = s.muted;
  const off = s.muted || s.volume === 0;
  if (!adjustingVolume) $('mini-vol').value = Math.round(s.volume * 100);
  $('mini-pct').textContent = `${Math.round(s.volume * 100)}%`;
  $('mini-pct').classList.toggle('muted', off);
  $('mini-vol').classList.toggle('muted', off);
  $('m-mute').innerHTML = off ? icons.volumeOff : icons.volume;
  $('m-mute').title = s.muted ? 'Unmute (M)' : 'Mute (M)';
}

api.onMiniTrack(setTrack);
api.onMiniCover(setCover);
api.onMiniStatus(setStatus);

// ---------- commands back to the player ----------
$('mini-open').onclick = () => send({ type: 'open' });
$('mini-close').onclick = () => send({ type: 'close' });
$('m-shuffle').onclick = () => send({ type: 'shuffle' });
$('m-prev').onclick = () => send({ type: 'prev' });
$('m-toggle').onclick = () => send({ type: 'toggle' });
$('m-next').onclick = () => send({ type: 'next' });
$('m-loop').onclick = () => send({ type: 'loop' });
$('m-mute').onclick = () => send({ type: 'mute' });

const seekbar = $('mini-seekbar');
seekbar.addEventListener('pointerdown', () => (seeking = true));
seekbar.addEventListener('pointercancel', () => (seeking = false));
seekbar.addEventListener('input', () => {
  // preview while dragging
  $('mini-cur').textContent = fmt((seekbar.value / 1000) * currentDur);
});
seekbar.addEventListener('change', () => {
  send({ type: 'seek', value: seekbar.value / 1000 });
  seeking = false;
});

const vol = $('mini-vol');
vol.addEventListener('pointerdown', () => (adjustingVolume = true));
vol.addEventListener('pointercancel', () => (adjustingVolume = false));
vol.addEventListener('input', () => {
  $('mini-pct').textContent = `${vol.value}%`;
  send({ type: 'volume', value: vol.value / 100 });
});
vol.addEventListener('change', () => {
  adjustingVolume = false;
});

// Same keys as the player window (they work while the mini-player has the focus)
const KEYS = {
  Space: { type: 'toggle' },
  KeyN: { type: 'next' },
  KeyP: { type: 'prev' },
  KeyS: { type: 'shuffle' },
  KeyL: { type: 'loop' },
  KeyM: { type: 'mute' },
  KeyO: { type: 'open' },
  Escape: { type: 'close' },
  ArrowLeft: { type: 'seekBy', value: -5 },
  ArrowRight: { type: 'seekBy', value: 5 },
  Minus: { type: 'volumeBy', value: -0.05 },
  NumpadSubtract: { type: 'volumeBy', value: -0.05 },
  Equal: { type: 'volumeBy', value: 0.05 },
  NumpadAdd: { type: 'volumeBy', value: 0.05 },
};
document.addEventListener('keydown', (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const cmd = KEYS[e.code];
  if (!cmd) return;
  e.preventDefault();
  if (e.repeat && cmd.type !== 'seekBy' && cmd.type !== 'volumeBy') return;
  send(cmd);
});
keepFocusOffButtons();

// No title bar: pressing an empty area drags the window
document.addEventListener('mousedown', (e) => {
  if (e.button === 0 && !e.target.closest('button, input')) api.miniDrag();
});

// ---------- ready: report the height (the window fits it) and ask the player for its state ----------
requestAnimationFrame(() => api.miniResize(Math.ceil($('mini').getBoundingClientRect().height)));
api.miniReady();
