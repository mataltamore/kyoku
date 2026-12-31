import { icons } from './icons.js';

// m:ss
export function fmt(sec) {
  if (!isFinite(sec) || sec < 0) return '0:00';
  const m = Math.floor(sec / 60),
    s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

// Short message in the player's library header (#toast)
let toastTimer = 0;
export function toast(text) {
  const t = document.getElementById('toast');
  if (!t) return;
  t.textContent = text;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    t.hidden = true;
  }, 3500);
}

// Confirms a button press: the label changes for a moment (the button keeps its width) and the button is highlighted
export function flashButton(btn, text, ms = 1400) {
  if (btn._flash) clearTimeout(btn._flash.timer);
  else btn._flash = { label: btn.textContent, width: btn.offsetWidth };
  btn.style.minWidth = btn._flash.width + 'px';
  btn.textContent = text;
  btn.classList.add('flash');
  btn._flash.timer = setTimeout(() => {
    btn.textContent = btn._flash.label;
    btn.style.minWidth = '';
    btn.classList.remove('flash');
    btn._flash = null;
  }, ms);
}

// Creates an element, optionally with a class and a text
export function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text !== undefined) e.textContent = text;
  return e;
}

// The generic cover: a small vinyl (see icons.note)
function noteIcon() {
  const t = document.createElement('template');
  t.innerHTML = icons.note;
  return t.content.firstChild;
}

// Fills a cover box: the generic icon first, replaced by the image once it has loaded (a song without a cover
// keeps the icon). A newer call for the same box cancels an older one that is still loading.
const loadedCovers = new Set();
export function showCover(box, url) {
  box.dataset.cover = url || '';
  if (url && loadedCovers.has(url)) {
    // loaded before: the browser has it, so the image replaces the icon at once (no flash when a list is redrawn)
    const img = new Image();
    img.src = url;
    box.classList.remove('no-cover');
    box.replaceChildren(img);
    return;
  }
  box.classList.add('no-cover'); // the placeholder: dashed border (style.css) until a cover is shown
  box.replaceChildren(noteIcon());
  if (!url) return;
  const img = new Image();
  img.onload = () => {
    loadedCovers.add(url);
    if (box.dataset.cover !== url) return;
    box.classList.remove('no-cover');
    box.replaceChildren(img);
  };
  img.src = url;
}

// Album, genre, track, time and year of a track as small text blocks, only what is known.
// Shown at the right of the player header and in the mini-player.
export function sideItems(t, duration) {
  return [
    t.album,
    t.genre,
    t.track ? `Track ${t.track}` : '',
    duration > 0 ? fmt(duration) : '',
    t.year ? String(t.year) : '',
  ]
    .filter(Boolean)
    .map((text) => {
      const item = el('div', 'm-item', text);
      item.title = text;
      return item;
    });
}

// Keeps keyboard focus off buttons so Space / Enter / Delete stay global shortcuts
export function keepFocusOffButtons() {
  for (const b of document.querySelectorAll('button')) b.tabIndex = -1;
  document.addEventListener('click', (e) => e.target.closest('button')?.blur());
}
