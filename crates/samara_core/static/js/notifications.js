/* =====================================================================
   PROJECT SAMARA :: Notification Bell (SSE) — Dynamic Panel Position
   ===================================================================== */
(() => {
'use strict';

const bell  = document.getElementById('notif-bell');
const badge = document.getElementById('notif-count');
const panel = document.getElementById('notif-panel');
const list  = document.getElementById('notif-list');

if (!bell || !badge) return;

let count = 0;
const items = [];

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

function fmtTime(iso) {
  try {
    return new Date(iso).toLocaleTimeString('en-US', {
      hour: '2-digit', minute: '2-digit', hour12: true,
    });
  } catch { return ''; }
}

// ---------------------------------------------------------------------
//  Posisi panel di bawah loceng
// ---------------------------------------------------------------------
function positionPanel() {
  if (!panel || !bell) return;
  const r = bell.getBoundingClientRect();
  const isMobile = window.innerWidth < 768;

  panel.style.top = (r.bottom + 8) + 'px';

  if (isMobile) {
    // Skrin kecil: center / hampir full width
    panel.style.left  = '12px';
    panel.style.right = '12px';
    panel.style.width = 'auto';
  } else {
    // Desktop: tepi kanan panel sejajar dengan tepi kanan loceng
    panel.style.left  = 'auto';
    panel.style.right = (window.innerWidth - r.right) + 'px';
    panel.style.width = '340px';
  }
}

// ---------------------------------------------------------------------
//  Render
// ---------------------------------------------------------------------
function render() {
  badge.textContent = count > 99 ? '99+' : String(count);
  badge.hidden = count === 0;

  if (!list) return;
  if (!items.length) {
    list.innerHTML = '<div class="notif-empty">Tiada notifikasi.</div>';
    return;
  }
  list.innerHTML = items.slice(0, 12).map(n => `
    <div class="notif-item">
      <div class="notif-item-title">${esc(n.title)}</div>
      <div class="notif-item-sub">${esc(n.sub)}</div>
      <div class="notif-item-time">${esc(n.time)}</div>
    </div>
  `).join('');
}

function push(ev) {
  let title = 'Notifikasi', sub = '';
  switch (ev.kind) {
    case 'new_external_user':
      title = '🆕 Pendaftaran Pengguna Baharu';
      sub   = `${ev.nama} · ${ev.emel}`;
      break;
    case 'password_reset_request':
      title = '🔑 Permintaan Reset Kata Laluan';
      sub   = ev.emel;
      break;
    case 'domain_alert':
      title = ev.title || 'Makluman';
      sub   = ev.body || '';
      break;
    default:
      sub = JSON.stringify(ev);
  }
  items.unshift({ title, sub, time: fmtTime(ev.at) });
  count++;
  render();

  if (typeof window.samaraToast === 'function') {
    window.samaraToast(title);
  }
}

// ---------------------------------------------------------------------
//  Toggle
// ---------------------------------------------------------------------
bell.addEventListener('click', (e) => {
  e.preventDefault();
  e.stopPropagation();
  if (!panel) return;

  const isOpen = panel.classList.toggle('show');
  if (isOpen) {
    positionPanel();
    count = 0;
    render();
  }
});

// Klik luar tutup
document.addEventListener('click', (e) => {
  if (!panel?.classList.contains('show')) return;
  if (!panel.contains(e.target) && !bell.contains(e.target)) {
    panel.classList.remove('show');
  }
});

// Esc tutup
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') panel?.classList.remove('show');
});

// Kekalkan panel di bawah loceng bila resize / scroll
window.addEventListener('resize', () => {
  if (panel?.classList.contains('show')) positionPanel();
});
window.addEventListener('scroll', () => {
  if (panel?.classList.contains('show')) positionPanel();
}, { passive: true });

// =====================================================================
//  SSE — hanya mula jika authenticated (opt-in via HTML)
// =====================================================================

// `notif-bell` hanya wujud di dashboard/layout admin.
// Kalau tiada bell → jangan buka SSE langsung.
if (bell) {
  const es = new EventSource('/api/realtime/notifications', { withCredentials: true });

  es.addEventListener('notifikasi', (e) => {
    try { push(JSON.parse(e.data)); } catch (err) { console.error('notif parse', err); }
  });

  es.onerror = () => {
    // Jangan retry kalau user tak authenticated (browser akan auto-retry)
    // Cukup biarkan — connection akan putus bila navigasi.
  };

  // Cleanup (Fix 1)
  function tutupSSE() {
    try { es.close(); } catch {}
  }
  window.addEventListener('pagehide', tutupSSE);
  window.addEventListener('beforeunload', tutupSSE);
}

// =====================================================================
//  PENTING: Tutup SSE sebelum navigasi / tab close
//  Elak "SSE leak" — connection tertinggal buka → queue fetch lain
// =====================================================================
function tutupSSE() {
  try { es?.close(); } catch {}
}
window.addEventListener('pagehide', tutupSSE);       // ← paling reliable
window.addEventListener('beforeunload', tutupSSE);   // ← fallback
document.addEventListener('visibilitychange', () => {
  // Optional: kalau tab hidden lama, tutup SSE untuk jimat connection
  if (document.visibilityState === 'hidden') {
    // Delay 30s supaya tak tutup kalau user cuma alt-tab sekejap
    setTimeout(() => {
      if (document.visibilityState === 'hidden') tutupSSE();
    }, 30000);
  }
});

render();
})();