/* =====================================================================
   PROJECT SAMARA :: Announcement Banner
   ===================================================================== */
(() => {
'use strict';

const DISMISS_KEY = 'samara-ann-dismissed';

function dismissedSet() {
  try {
    return new Set(JSON.parse(localStorage.getItem(DISMISS_KEY) || '[]'));
  } catch { return new Set(); }
}
function saveDismissed(set) {
  localStorage.setItem(DISMISS_KEY, JSON.stringify([...set]));
}

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, c =>
    ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
}

function iconFor(type) {
  const t = (type || 'INFO').toString().toUpperCase();
  if (t === 'WARNING') return '⚠️';
  if (t === 'PROMO')   return '🎉';
  return 'ℹ️';
}

function buildBanner(ann, container) {
  const jenis = (ann.kind || ann.type || 'INFO').toString();

  const el = document.createElement('div');
  el.className = 'ann-banner ann-' + jenis.toLowerCase();
  el.dataset.id = ann.id;

  el.innerHTML = `
    <div class="ann-content">
      <span class="ann-icon">${iconFor(jenis)}</span>
      <div class="ann-text">
        <b class="ann-title">${esc(ann.title)}</b>
        <span class="ann-body">${esc(ann.content)}</span>
      </div>
    </div>
    <button class="ann-close" aria-label="Tutup">×</button>
  `;

  el.querySelector('.ann-close').addEventListener('click', () => {
    const set = dismissedSet();
    set.add(ann.id);
    saveDismissed(set);
    el.style.animation = 'slideUp .25s ease-in forwards';
    setTimeout(() => el.remove(), 250);
  });

  container.appendChild(el);
}

async function loadAnnouncements() {
  const container = document.getElementById('ann-container');
  if (!container) return;

  try {
    const r = await fetch('/api/announcements/active', { credentials: 'same-origin' });
    if (!r.ok) return;
    const list = await r.json();
    const dismissed = dismissedSet();

    list.forEach(ann => {
      if (dismissed.has(ann.id)) return;
      buildBanner(ann, container);
    });
  } catch (e) {
    console.warn('[SAMARA] announcement load fail:', e);
  }
}

document.addEventListener('DOMContentLoaded', loadAnnouncements);
})();