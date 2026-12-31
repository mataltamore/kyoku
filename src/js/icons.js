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
  arrowUp: rounded('<path d="M12 19V5M6.5 10.5L12 5l5.5 5.5"/>'),
  arrowDown: rounded('<path d="M12 5v14M6.5 13.5L12 19l5.5-5.5"/>'),
  chevronDown: rounded('<path d="M6.5 9.5L12 15l5.5-5.5"/>'), // the arrow of the drop-down lists
  filter: rounded('<path d="M4 5.5h16l-6.2 7.6v5.4L10 20.5v-7.4z"/>'), // a funnel: Advanced search
  // a column is hidden (eye with a slash) or shown again (eye)
  hide: rounded(
    '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/><path d="M4 4l16 16"/>',
  ),
  show: rounded(
    '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/>',
  ),
  back: stroked('<path d="M19 12H5M11 6l-6 6 6 6"/>'),
  plus: stroked('<path d="M12 5v14M5 12h14"/>'),
  chevron: stroked('<path d="M6 9l6 6 6-6"/>'),
  search: stroked('<circle cx="11" cy="11" r="6"/><path d="M16 16l4 4"/>'),
  close: stroked('<path d="M6 6l12 12M18 6L6 18"/>'),
  expand: stroked('<path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7"/>'),
  // The cover of a song without one: the app logo (icons/icon.svg, same coordinates, without the gradients and blur
  // so many small copies stay cheap): near black record, grooves, two glare wedges, label in the accent color.
  note: `<svg viewBox="-12 -12 536 536" overflow="visible" aria-hidden="true">
    <circle cx="256" cy="256" r="256" style="fill:#131316"/>
    <circle cx="256" cy="256" r="254" fill="none" stroke="#fff" stroke-opacity="0.16" stroke-width="3"/>
    <g fill="none" stroke="#fff" stroke-width="3">
      <g stroke-opacity="0.1">
        <circle cx="256" cy="256" r="236"/><circle cx="256" cy="256" r="224"/><circle cx="256" cy="256" r="212"/>
        <circle cx="256" cy="256" r="200"/><circle cx="256" cy="256" r="188"/><circle cx="256" cy="256" r="176"/>
      </g>
      <circle cx="256" cy="256" r="164" stroke-opacity="0.24"/>
      <g stroke-opacity="0.1"><circle cx="256" cy="256" r="152"/><circle cx="256" cy="256" r="140"/><circle cx="256" cy="256" r="128"/></g>
    </g>
    <g transform="rotate(-6 256 256)" style="fill:#fff;fill-opacity:0.1">
      <path d="M360.5 162.9L438 94A244 244 0 0 1 480 168L386.3 204.9A140 140 0 0 0 360.5 162.9Z"/>
      <path d="M360.5 162.9L438 94A244 244 0 0 1 480 168L386.3 204.9A140 140 0 0 0 360.5 162.9Z" transform="rotate(180 256 256)"/>
    </g>
    <circle cx="256" cy="256" r="108" style="fill:var(--accent)"/>
    <circle cx="256" cy="256" r="88" fill="none" stroke="#000" stroke-opacity="0.22" stroke-width="5"/>
    <circle cx="256" cy="256" r="17" style="fill:#0e0e10"/>
  </svg>`,
  sort: rounded('<path class="up" d="M7.5 10L12 5.5l4.5 4.5"/><path class="dn" d="M7.5 14l4.5 4.5 4.5-4.5"/>'), // the chevrons are lit by CSS
};
