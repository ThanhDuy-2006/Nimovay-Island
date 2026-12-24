/* Cache only appearance, never account data. Other windows remain theme owners. */
(() => {
  const key = 'island-ui-appearance';
  const root = document.documentElement;
  const music = document.body.dataset.ui === 'music';
  const system = matchMedia('(prefers-color-scheme: dark)');
  let preferences = { colorMode: 'dark', accentColor: 'auto' };
  function read() { try { return JSON.parse(localStorage.getItem(key) || 'null'); } catch { return null; } }
  function apply(value) {
    if (!value || typeof value !== 'object') return;
    preferences = { ...preferences, ...value };
    root.dataset.themeMode = preferences.colorMode === 'auto' ? (system.matches ? 'dark' : 'light') : (preferences.colorMode === 'light' ? 'light' : 'dark');
    root.dataset.accent = preferences.accentColor || 'auto';
    root.classList.toggle('reduce-fx', !!preferences.reduceEffects);
  }
  if (music) {
    apply(read() || preferences);
    system.addEventListener('change', () => apply(preferences));
    addEventListener('storage', event => { if (event.key === key) apply(read()); });
    window.__TAURI__?.event?.listen('island-settings', event => apply(event.payload?.settings)).catch(() => {});
  } else {
    new MutationObserver(() => {
      if (!root.dataset.themeMode) return;
      const cached = read();
      const mode = cached?.colorMode === 'auto' ? 'auto' : root.dataset.themeMode;
      const value = { colorMode: mode, accentColor: root.dataset.accent || 'auto', reduceEffects: root.classList.contains('reduce-fx') };
      try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* Appearance still works without storage. */ }
    }).observe(root, { attributes: true, attributeFilter: ['data-theme-mode', 'data-accent', 'class'] });
  }
})();
