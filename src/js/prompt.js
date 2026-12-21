// Name prompt / confirmation window. The app decides what it asks (see prompt.rs).
import { api } from './api.js';

const $ = (id) => document.getElementById(id);
const cfg = await api.promptInit();
if (!cfg) api.promptCancel();

document.title = cfg.title;
$('plabel').textContent = cfg.label;
$('pdetail').textContent = cfg.detail || '';
$('pok').textContent = cfg.confirm;
$('prompt').classList.toggle('confirm', !cfg.input);
$('pinput').hidden = $('perror').hidden = !cfg.input;
if (cfg.input) {
  $('plabel').htmlFor = 'pinput';
  $('pinput').value = cfg.value;
  $('pinput').focus();
  $('pinput').select();
} else {
  $('pok').focus(); // confirmation: the confirm button is focused, so Enter confirms
}

// Tell the app how tall the content is, so the window fits it exactly
requestAnimationFrame(() => api.promptResize(Math.ceil($('prompt').getBoundingClientRect().height)));

async function submit() {
  $('perror').textContent = '';
  $('pok').disabled = true;
  const res = await api.promptSubmit($('pinput').value); // the window closes itself when accepted
  if (!res.ok) {
    $('perror').textContent = res.error || '';
    $('pok').disabled = false;
    $('pinput').focus();
  }
}

$('pok').onclick = submit;
$('pcancel').onclick = () => api.promptCancel();
$('pinput').addEventListener('input', () => {
  $('perror').textContent = '';
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && cfg.input) submit(); // in a confirmation Enter presses the focused (confirm) button
  if (e.key === 'Escape') api.promptCancel();
});
