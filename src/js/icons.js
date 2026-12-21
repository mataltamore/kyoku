// Minimal inline SVG icons (24x24, drawn in the current text color)
const svg = (body) => `<svg viewBox="0 0 24 24" aria-hidden="true">${body}</svg>`;
const STROKE = 'fill="none" stroke="currentColor" stroke-width="2"';
const stroked = (body) => svg(`<g ${STROKE}>${body}</g>`); // outline icons
// Volume icons: a rounded outline speaker (the mute button shows them larger, see style.css)
const rounded = (body) =>
  svg(
    `<g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${body}</g>`,
  );
const speaker = '<path d="M11 5L6.5 9H3.5v6h3L11 19z"/>';
const repeat = 'M4 11V9a3 3 0 0 1 3-3h13M17 3l3 3-3 3M20 13v2a3 3 0 0 1-3 3H4M7 21l-3-3 3-3';

export const icons = {
  play: svg('<path d="M8 5v14l11-7z"/>'),
  pause: svg('<rect x="6" y="5" width="4" height="14"/><rect x="14" y="5" width="4" height="14"/>'),
  prev: svg('<rect x="5" y="5" width="2" height="14"/><path d="M19 5v14L9 12z"/>'),
  next: svg('<path d="M5 5v14l10-7z"/><rect x="17" y="5" width="2" height="14"/>'),
  shuffle: stroked('<path d="M3 7h4l10 10h4M3 17h4l2.5-2.5M14.5 9.5L17 7h4M18 4l3 3-3 3M18 14l3 3-3 3"/>'),
  loop: stroked(`<path d="${repeat}"/>`),
  loopOne: stroked(`<path d="${repeat}M11 10.5l1.5-1v6"/>`),
  volume: rounded(`${speaker}<path d="M15 9.2a4 4 0 0 1 0 5.6M17.8 6.4a8 8 0 0 1 0 11.2"/>`),
  volumeOff: rounded(`${speaker}<path d="M15.5 9.5l5 5M20.5 9.5l-5 5"/>`),
  arrowUp: svg('<path d="M12 6l7 9H5z"/>'),
  arrowDown: svg('<path d="M12 18l-7-9h14z"/>'),
  sliders: stroked(
    '<path d="M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="17" r="2"/>',
  ),
  plus: stroked('<path d="M12 5v14M5 12h14"/>'),
  chevron: stroked('<path d="M6 9l6 6 6-6"/>'),
  search: stroked('<circle cx="11" cy="11" r="6"/><path d="M16 16l4 4"/>'),
  close: stroked('<path d="M6 6l12 12M18 6L6 18"/>'),
  expand: stroked('<path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7"/>'),
  note: svg('<circle cx="12" cy="12" r="4"/>'),
  sort: svg('<path class="up" d="M12 4l5 6H7z"/><path class="dn" d="M12 20l-5-6h10z"/>'), // the arrows are lit by CSS
};
