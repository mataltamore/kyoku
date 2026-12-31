// The search box, the sortable column headers and the advanced search panel.
// They choose the search text, the searched field and up to 3 sort levels; library.js applies them to the list.
import { api } from '../api.js';
import { el } from '../util.js';
import { icons } from '../icons.js';
import { getFilter, getView, getTrack, setQuery, setScope, setSorts, selectFirstIfOutsideView } from './library.js';

const $ = (id) => document.getElementById(id);
const search = $('search');
const DEFAULT_SORTS = [{ key: 'title', dir: 1 }];
let searchTimer = 0;

// ---------- Search box ----------
function showQuery(value) {
  // puts the text in the box and shows or hides the clear button
  search.value = value;
  $('search-clear').hidden = !value;
}

function clearSearch() {
  clearTimeout(searchTimer);
  showQuery('');
  setQuery('');
}

export function focusSearch() {
  search.focus();
  search.select();
}

// ---------- Sorting (column headers) ----------
const headers = [...document.querySelectorAll('.row.head [data-sort]')];

export function paintSort() {
  const first = getFilter().sorts[0];
  for (const h of headers) {
    h.classList.toggle('asc', !!first && h.dataset.sort === first.key && first.dir === 1);
    h.classList.toggle('desc', !!first && h.dataset.sort === first.key && first.dir === -1);
  }
  renderAdvancedSorts();
}

function resort(sorts) {
  setSorts(sorts);
  paintSort();
}

// ---------- Advanced search ----------
// Pick the field to search in and up to 3 sort levels, e.g. search album + sort by artist then track.
const SCOPES = [
  ['title', 'Title'],
  ['artist', 'Artist'],
  ['album', 'Album'],
  ['genre', 'Genre'],
  ['year', 'Year'],
  ['all', 'All fields'],
];
const SORT_KEYS = [
  ['title', 'Title'],
  ['artist', 'Artist'],
  ['album', 'Album'],
  ['genre', 'Genre'],
  ['track', 'Track'],
  ['duration', 'Time'],
  ['year', 'Year'],
];
const MAX_LEVELS = 3;
const levelEls = []; // { key: <select>, dir: <button> } per sort level

const scopeLabel = (value) => SCOPES.find((s) => s[0] === value)[1];

function chooseScope(value, apply = true) {
  setScope(value, apply);
  $('adv-scope').value = value;
  search.placeholder =
    value === 'all' ? 'Search everything (Ctrl+F)' : `Search ${scopeLabel(value).toLowerCase()} (Ctrl+F)`;
}

function renderAdvancedSorts() {
  const { sorts } = getFilter();
  levelEls.forEach((level, i) => {
    const s = sorts[i];
    level.key.value = s ? s.key : '';
    level.key.disabled = i > 0 && !sorts[i - 1]; // a level needs the one above it
    level.dir.hidden = !s;
    level.dir.innerHTML = s && s.dir === -1 ? icons.arrowDown : icons.arrowUp;
    level.dir.title = s ? (s.dir === 1 ? 'Ascending (click for descending)' : 'Descending (click for ascending)') : '';
  });
}

function setLevel(i, key) {
  const { sorts } = getFilter();
  const levels = Array.from({ length: MAX_LEVELS }, (_, n) => sorts[n] || null);
  levels[i] = key ? { key, dir: levels[i] ? levels[i].dir : 1 } : null;
  // a column can only be used once: drop it from the other levels
  resort(levels.filter((s, n) => s && (n === i || !key || s.key !== key)));
}

function flipLevel(i) {
  resort(getFilter().sorts.map((s, n) => (n === i ? { ...s, dir: -s.dir } : s)));
}

// A drop-down list with the app's own arrow instead of the browser's
function withArrow(select) {
  const box = el('span', 'adv-select');
  const arrow = el('span', 'adv-chev');
  arrow.innerHTML = icons.chevronDown;
  select.replaceWith(box);
  box.append(select, arrow);
  return box;
}

function buildAdvanced() {
  withArrow($('adv-scope'));
  $('adv-scope').replaceChildren(...SCOPES.map(([value, label]) => new Option(label, value)));
  $('adv-scope').onchange = (e) => chooseScope(e.target.value);

  for (let i = 0; i < MAX_LEVELS; i++) {
    if (i > 0) $('adv-sorts').appendChild(el('span', 'adv-then', 'then'));
    const key = el('select');
    key.title = i === 0 ? 'Sort by' : 'Then sort by';
    key.replaceChildren(new Option('None', ''), ...SORT_KEYS.map(([value, label]) => new Option(label, value)));
    key.onchange = () => setLevel(i, key.value);
    const dir = el('button', 'adv-dir');
    dir.onclick = () => flipLevel(i);
    $('adv-sorts').append(key, dir);
    withArrow(key); // the select moves into a box with its arrow
    levelEls.push({ key, dir });
  }

  $('adv-playlist').onclick = () => {
    // playlist from the songs shown now, in this order
    const view = getView();
    if (!view.length) return;
    const { query, scope } = getFilter();
    const q = query.trim();
    api.playlistFromList({
      name: !q ? '' : scope === 'all' ? q : `${scopeLabel(scope)}: ${q}`,
      paths: view.map((i) => getTrack(i).path),
    });
  };
  $('adv-reset').onclick = () => {
    chooseScope('title', false);
    resort(DEFAULT_SORTS.map((s) => ({ ...s }))); // redraws once, with the new scope too
  };
}

function toggleAdvanced(show = $('advanced').hidden) {
  $('advanced').hidden = !show;
  $('adv-toggle').classList.toggle('on', show);
  $('adv-toggle').setAttribute('aria-pressed', String(show));
  if (show) focusSearch();
}

// The list changed: Create playlist needs at least one song
export function onViewChanged(view) {
  $('adv-playlist').disabled = !view.length;
}

// ---------- Keyboard ----------
// Keys that belong to the search controls. Returns true when the key is dealt with here (the global shortcuts
// of main.js must not run): Ctrl+F, the advanced panel while it is open, and typing in the search box.
export function handleSearchKey(e) {
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.shiftKey && !$('advanced').hidden) {
    if (e.code === 'KeyS') {
      $('adv-playlist').click();
      e.preventDefault();
      return true;
    }
    if (e.code === 'KeyR') {
      $('adv-reset').click();
      e.preventDefault();
      return true;
    }
  }
  if (e.target.closest && e.target.closest('#advanced')) {
    // dropdowns keep their own arrow/enter keys
    if (e.key === 'Escape') toggleAdvanced(false);
    return true;
  }
  if (e.target === search) {
    // while typing only these keys are shortcuts
    if (e.key === 'Escape') {
      if (search.value) clearSearch();
      else search.blur();
    } else if (e.key === 'ArrowDown' || e.key === 'Enter') {
      clearTimeout(searchTimer);
      setQuery(search.value);
      search.blur();
      selectFirstIfOutsideView();
    } else return true;
    e.preventDefault();
    return true;
  }
  if (mod && e.code === 'KeyF') {
    focusSearch();
    e.preventDefault();
    return true;
  }
  return false;
}

export function initSearch() {
  $('search-ic').innerHTML = icons.search;
  $('search-clear').innerHTML = icons.close;
  search.addEventListener('input', () => {
    $('search-clear').hidden = !search.value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => setQuery(search.value), 120);
  });
  $('search-clear').onclick = () => {
    clearSearch();
    search.focus();
  };

  for (const h of headers) {
    h.innerHTML = `<span class="sort-label">${h.textContent}</span><span class="sort-ic">${icons.sort}</span>`;
    h.title = `Sort by ${h.textContent.trim().toLowerCase()}`;
    h.onclick = () => {
      const key = h.dataset.sort,
        first = getFilter().sorts[0];
      // same column: flip the primary level (keeps the other levels); another column: plain single sort
      resort(
        first && first.key === key ? [{ key, dir: -first.dir }, ...getFilter().sorts.slice(1)] : [{ key, dir: 1 }],
      );
    };
  }

  $('adv-toggle').innerHTML = icons.filter;
  $('adv-toggle').onclick = () => toggleAdvanced();
  buildAdvanced();
  chooseScope('title', false); // no redraw yet: the library is not loaded
  api.onAdvancedSearch(() => toggleAdvanced());
  paintSort();
}
