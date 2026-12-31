// Queue window: lists the queue kept by the player window; commands (play now, remove, clear) go back to it.
import { api, coverUrl } from './api.js';
import { fmt, el, showCover } from './util.js';
import { icons } from './icons.js';
import { menuKeys, HELPER_KEYS } from './menukeys.js';

menuKeys(HELPER_KEYS);

const $ = (id) => document.getElementById(id);
const send = (cmd) => api.queueCommand(cmd);

function render(list) {
  $('qcount').textContent = list.length ? `${list.length} ${list.length === 1 ? 'song' : 'songs'}` : '';
  $('qclear').disabled = !list.length;

  if (!list.length) {
    $('qlist').replaceChildren(
      el(
        'div',
        'q-empty',
        'The queue is empty. Right click a song and choose "Add to queue" (or select it and press Q).',
      ),
    );
    return;
  }

  const frag = document.createDocumentFragment();
  list.forEach((q, i) => {
    const row = el('div', 'q-row');
    row.title = 'Double click to play now';
    row.ondblclick = () => send({ type: 'play', index: i });

    const cover = el('div', 'r-cover');
    showCover(cover, q.path ? coverUrl(q.path) : '');

    const main = el('div', 'q-main');
    main.append(el('div', 'q-title', q.title), el('div', 'q-artist', q.artist));

    const remove = el('button', 'q-remove');
    remove.title = 'Remove from queue';
    remove.tabIndex = -1;
    remove.innerHTML = icons.close;
    remove.onclick = (e) => {
      e.stopPropagation();
      send({ type: 'remove', index: i });
    };

    row.append(
      el('div', 'q-num', i + 1),
      cover,
      main,
      el('div', 'q-time', q.duration > 0 ? fmt(q.duration) : '--:--'),
      remove,
    );
    frag.appendChild(row);
  });
  $('qlist').replaceChildren(frag);
}

$('qclear').onclick = () => send({ type: 'clear' });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') api.closeWindow();
  if (e.ctrlKey && e.key === 'Delete') {
    $('qclear').click();
    e.preventDefault();
  }
});
api.onQueue(render);
render(await api.queueGet());
