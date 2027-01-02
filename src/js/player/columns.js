// Collapsing columns of the song list: a button in each column header (all but the title) shrinks the column to a narrow
// strip (its cells are emptied) and the same button, which stays in the strip, shows it again. The choice is kept in
// settings.json. Columns can also be switched off altogether in View > Show columns (hidden: they leave the grid).
// The mobile layout has no collapsing (the buttons are hidden and the columns keep their normal width).
import { api } from '../api.js';
import { icons } from '../icons.js';

const $ = (id) => document.getElementById(id);
const STRIP = '28px'; // width of a collapsed column
let collapsed = new Set();
let hidden = new Set(); // switched off in View > Show columns: not in the list at all
let albumsView = false; // View > Show library as > Albums: an opened album has one album, so the Album column is left out
const desktop = matchMedia('(min-width: 768px)');

// The columns that are off: the ones chosen in View > Show columns, plus Album while the library is shown as albums
const columnsOff = () => (albumsView ? new Set([...hidden, 'album']) : hidden);

function apply() {
  const root = document.documentElement;
  const off = columnsOff();
  for (const h of document.querySelectorAll('.row.head > [data-sort]')) {
    const key = h.dataset.sort;
    const button = h.querySelector('.col-toggle');
    if (!button) continue; // the title has none
    const is = desktop.matches && collapsed.has(key);
    // --w-<column> is the width of a column in --cols (style.css); without the property the default applies
    if (is) root.style.setProperty(`--w-${key}`, STRIP);
    else root.style.removeProperty(`--w-${key}`);
    h.classList.toggle('collapsed', is);
    button.innerHTML = is ? icons.show : icons.hide;
    button.title = `${is ? 'Show' : 'Hide'} the ${h.querySelector('.sort-label').textContent.trim().toLowerCase()} column`;
  }
  $('scroll').dataset.collapsed = desktop.matches ? [...collapsed].join(' ') : ''; // the cells of these columns are emptied by CSS

  // The hidden columns leave the grid: --cols only lists the columns that are shown (style.css has the cells display:none).
  // The mobile layout shows title, artist, time and track, in this order.
  const order = desktop.matches
    ? ['title', 'artist', 'album', 'genre', 'track', 'duration', 'year']
    : ['title', 'artist', 'duration', 'track'];
  root.style.setProperty(
    '--cols',
    ['var(--cover)', ...order.filter((key) => !off.has(key)).map((key) => `var(--w-${key})`)].join(' '),
  );
  $('scroll').dataset.hidden = [...off].join(' ');
}

// Called by collections.js when View > Show library as changes (the choice in Show columns is not touched)
export function setAlbumsView(on) {
  if (albumsView === on) return;
  albumsView = on;
  apply();
}

function toggle(key) {
  if (collapsed.has(key)) collapsed.delete(key);
  else collapsed.add(key);
  apply();
  api.columnsSet([...collapsed]);
}

export function initColumns() {
  for (const h of document.querySelectorAll('.row.head > [data-sort]')) {
    const key = h.dataset.sort;
    if (key === 'title') continue; // the title always stays
    const button = document.createElement('button');
    button.className = 'col-toggle';
    button.tabIndex = -1;
    button.onclick = (e) => {
      e.stopPropagation(); // not a click on the header (which sorts)
      toggle(key);
    };
    h.appendChild(button);
    // a click on a collapsed header shows the column again instead of sorting
    h.addEventListener(
      'click',
      (e) => {
        if (!collapsed.has(key)) return;
        e.stopImmediatePropagation();
        toggle(key);
      },
      true,
    );
  }
  apply();
  desktop.onchange = apply;
  api.columnsGet().then((columns) => {
    collapsed = new Set(columns.collapsed.filter((key) => key !== 'title'));
    hidden = new Set(columns.hidden.filter((key) => key !== 'title'));
    apply();
  });
  api.onColumnsHidden((list) => {
    hidden = new Set(list.filter((key) => key !== 'title'));
    apply();
  });
}
