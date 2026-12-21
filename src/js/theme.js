// Loaded as a plain script in the <head> of every page (not a module), so it runs before the first paint.
// The accent color comes from settings.json: the app injects it as window.__ACCENT__ when it creates the window,
// and sends 'theme:changed' when the user picks another theme in the View menu.
(() => {
  const setAccent = (color) => document.documentElement.style.setProperty('--accent', color);

  if (window.__ACCENT__) setAccent(window.__ACCENT__);

  window.__TAURI__.event.listen('theme:changed', ({ payload }) => {
    setAccent(payload.accent);
    document.dispatchEvent(new Event('themechange')); // lets canvas drawing pick up the new color
  });

  // The webview's own context menu (Back, Reload, Inspect...) has no place in the app; text fields keep theirs.
  document.addEventListener('contextmenu', (e) => {
    if (!e.target.closest('input, textarea')) e.preventDefault();
  });
})();
