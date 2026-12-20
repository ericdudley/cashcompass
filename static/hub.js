(() => {
  const closeSwitcher = (event) => {
    const switcher = document.getElementById('module-switcher');
    if (!switcher || !switcher.open) return;
    if (event.type === 'keydown') {
      if (event.key === 'Escape') switcher.open = false;
      return;
    }
    if (!switcher.contains(event.target)) {
      switcher.open = false;
    }
  };

  const syncThemePickers = () => {
    const theme =
      document.documentElement.getAttribute('data-theme') ||
      localStorage.getItem('cashcompass-theme') ||
      'abyss';
    document.querySelectorAll('[data-theme-picker]').forEach((el) => {
      el.value = theme;
    });
  };

  document.addEventListener('click', closeSwitcher);
  document.addEventListener('keydown', closeSwitcher);
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', syncThemePickers);
  } else {
    syncThemePickers();
  }
})();
