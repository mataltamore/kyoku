// Collapsing columns of the song list: a button in each column header (all but the title) shrinks the column to a narrow
// strip (its cells are emptied) and the same button, which stays in the strip, shows it again. The choice is kept in
// settings.json. The mobile layout has no collapsing (the buttons are hidden and the columns keep their normal width).
import { api } from '../api.js';
import { icons } from '../icons.js';

const $ = (id) => document.getElementById(id);
const STRIP = '28px'; // width of a collapsed column
let collapsed = new Set();
const desktop = matchMedia('(min-width: 768px)');

function apply() {
  const root = document.documentElement;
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
  api.columnsGet().then((list) => {
    collapsed = new Set(list.filter((key) => key !== 'title'));
    apply();
  });
}
