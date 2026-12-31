// Metadata editor window: a key | value table plus the cover. Saving is done by the app (src-tauri/src/editor.rs and tags.rs).
import { api, coverUrl } from './api.js';
import { el, showCover } from './util.js';
import { menuKeys, HELPER_KEYS } from './menukeys.js';

menuKeys(HELPER_KEYS);

const $ = (id) => document.getElementById(id);
const data = await api.editorGet();
if (!data) api.editorCancel();

$('ename').textContent = data.name;
$('epath').textContent = data.dir;
showCover($('ecover'), coverUrl(data.path));

// One row per field: key | value
for (const f of data.fields) {
  const input = el(f.multiline ? 'textarea' : 'input');
  if (f.multiline) input.rows = 3;
  input.dataset.key = f.key;
  input.value = f.value;
  const td = el('td');
  td.appendChild(input);
  const tr = el('tr');
  tr.append(el('th', '', f.label), td);
  $('efields').appendChild(tr);
}

function setBusy(busy) {
  for (const id of ['pick', 'cancel', 'confirm']) $(id).disabled = busy;
  $('confirm').textContent = busy ? 'Saving...' : 'Confirm';
}

$('pick').onclick = async () => {
  const preview = await api.editorPickCover(); // the chosen image as a data URL, null when cancelled
  if (preview) showCover($('ecover'), preview);
};

$('cancel').onclick = () => api.editorCancel();

$('confirm').onclick = async () => {
  $('eerror').textContent = '';
  const values = {};
  document.querySelectorAll('[data-key]').forEach((field) => (values[field.dataset.key] = field.value));
  setBusy(true);
  const res = await api.editorSave(values); // window closes itself on success
  if (!res.ok) {
    $('eerror').textContent = res.error;
    setBusy(false);
  }
};

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') api.editorCancel();
  if (e.key === 'Enter' && e.ctrlKey) $('confirm').click();
  if (e.ctrlKey && e.code === 'KeyO') {
    $('pick').click();
    e.preventDefault();
  }
});
