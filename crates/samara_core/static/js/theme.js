/* =====================================================================
   PROJECT SAMARA :: Theme Switcher
   ===================================================================== */
(() => {
'use strict';

const STORAGE_KEY = 'samara-theme';
const THEMES = ['light', 'dark', 'emerald'];
const LABELS = {
  light:   { ms: 'Cerah (Navy)',   en: 'Light (Navy)' },
  dark:    { ms: 'Gelap',           en: 'Dark' },
  emerald: { ms: 'Emerald / Emas', en: 'Emerald / Gold' },
};

function applyTheme(t) {
  if (!THEMES.includes(t)) t = 'light';
  document.documentElement.setAttribute('data-theme', t);
  localStorage.setItem(STORAGE_KEY, t);
  document.querySelectorAll('.theme-menu-item').forEach(el => {
    el.classList.toggle('active', el.dataset.theme === t);
  });
  window.dispatchEvent(new CustomEvent('samara:theme-changed', { detail: { theme: t } }));
}

function getStoredTheme() {
  return localStorage.getItem(STORAGE_KEY) || 'light';
}

function buildMenuHTML() {
  const cur = getStoredTheme();
  const lang = document.documentElement.lang || 'ms';
  const useEn = lang.startsWith('en');
  return THEMES.map(t => `
    <div class="theme-menu-item ${t === cur ? 'active' : ''}" data-theme="${t}">
      <span class="theme-swatch ${t}"></span>
      <span>${useEn ? LABELS[t].en : LABELS[t].ms}</span>
    </div>
  `).join('');
}

// Pasang pada setiap `.theme-switch` yang dijumpai
function mountSwitches() {
  document.querySelectorAll('.theme-switch').forEach(sw => {
    if (sw.dataset.mounted === '1') return;
    sw.dataset.mounted = '1';
    sw.innerHTML = `
      <button type="button" class="theme-switch-btn" aria-label="Tukar tema">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none"
             stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <circle cx="12" cy="12" r="4"/>
          <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41
                   M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>
        </svg>
        <span class="theme-switch-label">${useEnLabel()}</span>
      </button>
      <div class="theme-menu">${buildMenuHTML()}</div>
    `;

    const btn  = sw.querySelector('.theme-switch-btn');
    const menu = sw.querySelector('.theme-menu');

    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      menu.classList.toggle('show');
    });

    menu.addEventListener('click', (e) => {
      const item = e.target.closest('.theme-menu-item');
      if (!item) return;
      applyTheme(item.dataset.theme);
      menu.classList.remove('show');
      btn.querySelector('.theme-switch-label').textContent = useEnLabel();
    });

    document.addEventListener('click', () => menu.classList.remove('show'));
  });
}

function useEnLabel() {
  const lang = document.documentElement.lang || 'ms';
  const t = getStoredTheme();
  return (lang.startsWith('en') ? LABELS[t].en : LABELS[t].ms);
}

// Init
applyTheme(getStoredTheme());
document.addEventListener('DOMContentLoaded', mountSwitches);
// Sediakan endpoint untuk i18n panggil balik
window.samaraTheme = { apply: applyTheme, get: getStoredTheme, remount: mountSwitches };
})();