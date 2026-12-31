// The keys of the menus (Ctrl+O, Ctrl+1, F1...). The native menu handles them itself, but on some systems the web view
// keeps the keys for itself and the menu never sees them: so every window also listens here and asks the app to run the
// menu item (menu_shortcut). If both see a key the app runs it once (menu.rs `fresh`).
import { api } from './api.js';

// key (with its modifiers) -> id of the menu item
export const PLAYER_KEYS = {
  'ctrl+KeyO': 'file:source',
  'ctrl+KeyR': 'file:reload',
  'ctrl+KeyE': 'file:edit',
  'ctrl+KeyM': 'file:minimize',
  'ctrl+KeyW': 'file:close',
  'ctrl+KeyQ': 'file:exit',
  'ctrl+Digit1': 'libview:songs',
  'ctrl+Digit2': 'libview:albums',
  'ctrl+Digit3': 'libview:playlists',
  'ctrl+shift+KeyQ': 'view:queue',
  'ctrl+shift+KeyP': 'view:playlists',
  F1: 'help:shortcuts',
  F12: 'help:devtools',
};

// Playlists, Queue, metadata editor, About and Keyboard shortcuts windows
export const HELPER_KEYS = {
  'ctrl+KeyW': 'win:close',
  F1: 'help:shortcuts',
  F12: 'help:devtools',
};

export function menuKeys(keys) {
  document.addEventListener(
    'keydown',
    (e) => {
      if (e.repeat || e.altKey) return;
      const combo = `${e.ctrlKey || e.metaKey ? 'ctrl+' : ''}${e.shiftKey ? 'shift+' : ''}${e.code}`;
      const id = keys[combo];
      if (!id) return;
      e.preventDefault();
      api.menuShortcut(id);
    },
    true, // before the other key handlers of the page
  );
}
