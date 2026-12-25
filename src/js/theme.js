// Loaded as a plain script in the <head> of every page (not a module), so it runs before the first paint.
// The accent color and night mode come from settings.json: the app injects them as window.__ACCENT__ and
// window.__NIGHT__ when it creates the window, and sends 'theme:changed' when the user changes them in the Preferences menu.
(() => {
  const root = document.documentElement;
  let accent = window.__ACCENT__;
  let night = window.__NIGHT__ !== false; // night mode is the default

  // On the light background the pastel accents are too pale for text and thin lines: darken them (30% towards black)
  const darken = (hex) => {
    const n = parseInt(hex.slice(1), 16);
    const channel = (shift) => Math.round(((n >> shift) & 255) * 0.7);
    return '#' + [16, 8, 0].map((s) => channel(s).toString(16).padStart(2, '0')).join('');
  };

  const apply = () => {
    root.dataset.mode = night ? 'night' : 'day';
    if (accent) root.style.setProperty('--accent', night ? accent : darken(accent));
  };
  apply();

  window.__TAURI__.event.listen('theme:changed', ({ payload }) => {
    accent = payload.accent;
    night = payload.night;
    apply();
    document.dispatchEvent(new Event('themechange')); // lets canvas drawing pick up the new color
  });

  // The webview's own context menu (Back, Reload, Inspect...) has no place in the app; text fields keep theirs.
  document.addEventListener('contextmenu', (e) => {
    if (!e.target.closest('input, textarea')) e.preventDefault();
  });
})();
