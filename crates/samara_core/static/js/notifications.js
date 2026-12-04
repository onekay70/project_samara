/* =====================================================================
   PROJECT SAMARA :: Notification Bell — API inbox + SSE wakeup
   ===================================================================== */
(() => {
'use strict';

const bell  = document.getElementById('notif-bell');
const badge = document.getElementById('notif-count');
const panel = document.getElementById('notif-panel');
const list  = document.getElementById('notif-list');

if (!bell || !badge) return;

let unread = 0;
let items = [];
let es = null;

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

function fmtTime(iso) {
  try {
    return new Date(iso).toLocaleString('ms-MY', {
      day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit',
    });
  } catch { return ''; }
}

function positionPanel() {
  if (!panel || !bell) return;
  const r = bell.getBoundingClientRect();
  const isMobile = window.innerWidth < 768;
  panel.style.top = (r.bottom + 8) + 'px';
  if (isMobile) {
    panel.style.left = '12px';
    panel.style.right = '12px';
    panel.style.width = 'auto';
  } else {
    panel.style.left = 'auto';
    panel.style.right = (window.innerWidth - r.right) + 'px';
    panel.style.width = '360px';
  }
}

function renderBadge() {
  badge.textContent = unread > 99 ? '99+' : String(unread);
  badge.hidden = unread === 0;
}

function renderList() {
  if (!list) return;
  if (!items.length) {
    list.innerHTML = '<div class="notif-empty">Tiada notifikasi.</div>';
    return;
  }
  list.innerHTML = `
    <div style="display:flex;justify-content:flex-end;padding:6px 10px 0;">
      <button type="button" class="btn btn-ghost btn-sm" id="notif-read-all">Tanda semua dibaca</button>
    </div>
  ` + items.map((n) => `
    <button type="button" class="notif-item" data-id="${esc(n.id)}"
            style="display:block;width:100%;text-align:left;border:0;background:${n.read_at ? 'transparent' : 'var(--surface-2, rgba(0,0,0,.03))'};cursor:pointer;">
      <div class="notif-item-title">${esc(n.title)}${n.read_at ? '' : ' ·'}</div>
      <div class="notif-item-sub">${esc(n.body || '')}</div>
      <div class="notif-item-time">${esc(fmtTime(n.created_at))}</div>
    </button>
  `).join('');

  document.getElementById('notif-read-all')?.addEventListener('click', async (e) => {
    e.preventDefault();
    e.stopPropagation();
    await markAllRead();
  });
}

async function refreshUnread() {
  try {
    const r = await fetch('/api/notifications/unread-count', { credentials: 'same-origin' });
    if (!r.ok) { unread = 0; renderBadge(); return; }
    const d = await r.json();
    unread = Number(d.count) || 0;
    renderBadge();
  } catch {
    /* ignore */
  }
}

async function refreshList() {
  try {
    const r = await fetch('/api/notifications?page=1&per_page=20', { credentials: 'same-origin' });
    if (!r.ok) {
      items = [];
      renderList();
      return;
    }
    const d = await r.json();
    items = Array.isArray(d.data) ? d.data : [];
    renderList();
  } catch {
    items = [];
    renderList();
  }
}

async function syncInbox() {
  await Promise.all([refreshUnread(), panel?.classList.contains('show') ? refreshList() : Promise.resolve()]);
}

async function markRead(id) {
  const r = await fetch('/api/notifications/' + encodeURIComponent(id) + '/read', {
    method: 'POST', credentials: 'same-origin',
  });
  if (!r.ok) return;
  await syncInbox();
}

async function markAllRead() {
  const r = await fetch('/api/notifications/read-all', {
    method: 'POST', credentials: 'same-origin',
  });
  if (!r.ok) return;
  await syncInbox();
}

bell.addEventListener('click', async (e) => {
  e.preventDefault();
  e.stopPropagation();
  if (!panel) return;
  const isOpen = panel.classList.toggle('show');
  if (isOpen) {
    positionPanel();
    await refreshList();
  }
});

list?.addEventListener('click', async (e) => {
  const btn = e.target.closest('[data-id]');
  if (!btn) return;
  e.preventDefault();
  e.stopPropagation();
  const id = btn.getAttribute('data-id');
  if (id) await markRead(id);
});

document.addEventListener('click', (e) => {
  if (!panel?.classList.contains('show')) return;
  if (!panel.contains(e.target) && !bell.contains(e.target)) {
    panel.classList.remove('show');
  }
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') panel?.classList.remove('show');
});

window.addEventListener('resize', () => {
  if (panel?.classList.contains('show')) positionPanel();
});
window.addEventListener('scroll', () => {
  if (panel?.classList.contains('show')) positionPanel();
}, { passive: true });

function tutupSSE() {
  try { es?.close(); } catch { /* ignore */ }
  es = null;
}

function bukaSSE() {
  tutupSSE();
  es = new EventSource('/api/realtime/notifications', { withCredentials: true });
  es.addEventListener('notifikasi', () => {
    syncInbox();
    try { window.dispatchEvent(new CustomEvent('samara:notif')); } catch { /* ignore */ }
  });
  es.onerror = () => { /* browser auto-retry while page hidup */ };
}

window.addEventListener('pagehide', tutupSSE);
window.addEventListener('beforeunload', tutupSSE);
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') {
    if (!es) bukaSSE();
    syncInbox();
  }
});

bukaSSE();
syncInbox();
renderBadge();
})();
