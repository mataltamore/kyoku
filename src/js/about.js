// About window: version and project link. The link can be clicked to open it, or copied with the button (see update.rs).
import { api } from './api.js';
import { menuKeys, HELPER_KEYS } from './menukeys.js';

menuKeys(HELPER_KEYS);

const $ = (id) => document.getElementById(id);
const info = await api.aboutInfo();

$('aversion').textContent = `Version ${info.version}`;
$('alink').textContent = info.url;

// A click opens the link, except when the user was only selecting its text to copy it
$('alink').onclick = (e) => {
  e.preventDefault();
  if (!String(window.getSelection()).trim()) api.aboutOpen();
};

$('acopy').onclick = async () => {
  try {
    await navigator.clipboard.writeText(info.url);
  } catch {
    // the clipboard API can be refused: select the text and copy it the old way
    const range = document.createRange();
    range.selectNodeContents($('alink'));
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    document.execCommand('copy');
  }
  $('acopy').textContent = 'Copied';
  setTimeout(() => ($('acopy').textContent = 'Copy link'), 1500);
};

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') api.closeWindow();
});
