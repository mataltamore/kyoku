// Keyboard shortcuts window (Help > Keyboard shortcuts): every key of the app, grouped by window.
// Keep this list in step with the key handlers in player/main.js, player/search.js, mini.js, playlists.js,
// queue.js, editor.js, prompt.js and the accelerators in menu.rs.
import { api } from './api.js';
import { el } from './util.js';
import { menuKeys, HELPER_KEYS } from './menukeys.js';

menuKeys(HELPER_KEYS);

// A key combination is written with "+" between its keys; alternatives are separated by " / "
const GROUPS = [
  {
    title: 'Playback (player and mini-player)',
    rows: [
      ['Play / pause', 'Space'],
      ['Next song', 'N'],
      ['Previous song', 'P'],
      ['Shuffle on / off', 'S'],
      ['Change loop mode', 'L'],
      ['Mute / unmute', 'M'],
      ['Seek back 5 seconds', 'Left'],
      ['Seek forward 5 seconds', 'Right'],
      ['Volume down', '- / Numpad -'],
      ['Volume up', '+ / Numpad +'],
    ],
  },
  {
    title: 'Song list',
    rows: [
      ['Select the next / previous song', 'Down / Up'],
      ['Select the first / last song', 'Home / End'],
      ['Play the selected song', 'Enter'],
      ['Add the selected song to the queue', 'Q'],
      ['Show / hide song details', 'D'],
      ['Search', 'Ctrl+F'],
      ['Back from an opened album or playlist', 'Esc / Mouse back button'],
      ['Open again the album or playlist you went back from', 'Mouse forward button'],
    ],
  },
  {
    title: 'Search box',
    rows: [
      ['Clear the search (press again to leave the box)', 'Esc'],
      ['Go to the results', 'Down / Enter'],
    ],
  },
  {
    title: 'Advanced search',
    rows: [
      ['Create a playlist from the results', 'Ctrl+Shift+S'],
      ['Reset the filters', 'Ctrl+Shift+R'],
      ['Close the panel', 'Esc'],
    ],
  },
  {
    title: 'Menus',
    rows: [
      ['Change source folder', 'Ctrl+O'],
      ['Reload player', 'Ctrl+R'],
      ['Edit metadata of the selected song', 'Ctrl+E'],
      ['Show the library as songs', 'Ctrl+1'],
      ['Show the library as albums', 'Ctrl+2'],
      ['Show the library as playlists', 'Ctrl+3'],
      ['Open the queue', 'Ctrl+Shift+Q'],
      ['Open the playlists', 'Ctrl+Shift+P'],
      ['Minimize window (background mode only)', 'Ctrl+M'],
      ['Close window (background mode only)', 'Ctrl+W'],
      ['Exit', 'Ctrl+Q'],
    ],
  },
  {
    title: 'Playlists window',
    rows: [
      ['New playlist', 'Ctrl+N'],
      ['Select the next / previous playlist', 'Down / Up'],
      ['Play the playlist', 'Enter'],
      ['Shuffle the playlist', 'S'],
      ['Add the playlist to the queue', 'Q'],
      ['Rename the playlist', 'F2'],
      ['Delete the playlist', 'Delete'],
      ['Cancel a drag / close the window', 'Esc'],
    ],
  },
  {
    title: 'Queue window',
    rows: [
      ['Clear the queue', 'Ctrl+Delete'],
      ['Close the window', 'Esc'],
    ],
  },
  {
    title: 'Metadata editor',
    rows: [
      ['Choose a cover image', 'Ctrl+O'],
      ['Save', 'Ctrl+Enter'],
      ['Cancel', 'Esc'],
    ],
  },
  {
    title: 'Mini-player (besides the playback keys)',
    rows: [
      ['Open the player window', 'O'],
      ['Close the mini-player', 'Esc'],
    ],
  },
  {
    title: 'Name and confirmation windows',
    rows: [
      ['Accept', 'Enter'],
      ['Cancel', 'Esc'],
    ],
  },
  {
    title: 'Every window with a menu bar',
    rows: [
      ['Keyboard shortcuts', 'F1'],
      ['Toggle developer tools', 'F12'],
      ['Close the window (all except the player window)', 'Ctrl+W'],
    ],
  },
];

// "Ctrl+Shift+F" -> three keys (a "+" between two letters joins keys; a lone "+" is the plus key); "Down / Up" -> alternatives
function keys(text) {
  const box = el('div', 'sc-keys');
  text.split(' / ').forEach((alt, i) => {
    if (i) box.append(' / ');
    alt.split(/(?<=\w)\+(?=\w)/).forEach((k, j) => {
      if (j) box.append('+');
      const key = document.createElement('kbd');
      key.textContent = k;
      box.append(key);
    });
  });
  return box;
}

const frag = document.createDocumentFragment();
for (const group of GROUPS) {
  const section = el('section', 'sc-group');
  section.append(el('h2', '', group.title));
  for (const [what, key] of group.rows) {
    const row = el('div', 'sc-row');
    row.append(el('span', 'sc-desc', what), keys(key));
    section.append(row);
  }
  frag.append(section);
}
document.getElementById('sc-list').replaceChildren(frag);

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') api.closeWindow();
});
