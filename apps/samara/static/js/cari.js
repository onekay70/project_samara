/* =====================================================================
   SAMARA :: Carian global — /app-static/js/cari.js
   ===================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const input = $('q');
  const meta = $('meta');
  const list = $('hasil');
  let timer = null;
  let lastQ = '';

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }

  function renderEmpty(msg) {
    list.innerHTML = '';
    meta.textContent = msg;
  }

  async function run(q) {
    if (q === lastQ) return;
    lastQ = q;
    if (q.length < 2) {
      renderEmpty('Taip sekurang-kurangnya 2 aksara.');
      return;
    }
    meta.textContent = 'Mencari…';
    const r = await fetch('/api/cari?' + new URLSearchParams({ q }), {
      credentials: 'same-origin',
    });
    if (!r.ok) {
      renderEmpty(r.status === 403 ? 'Tiada kebenaran.' : 'Carian gagal.');
      return;
    }
    const d = await r.json();
    if (d.ralat) {
      renderEmpty(d.ralat);
      return;
    }
    const rows = d.results || [];
    const parts = Object.entries(d.counts || {})
      .filter(([, n]) => n > 0)
      .map(([k, n]) => `${k}: ${n}`);
    meta.textContent = rows.length
      ? `${rows.length} keputusan` + (parts.length ? ` (${parts.join(', ')})` : '')
      : 'Tiada padanan.';
    list.innerHTML = '';
    rows.forEach((hit) => {
      const a = document.createElement('a');
      a.className = 'cari-item';
      a.href = hit.url || '#';
      a.innerHTML = `
        <div class="sumber">${esc(hit.label || hit.sumber)}</div>
        <div class="tajuk">${esc(hit.tajuk)}</div>
        <div class="sub">${esc(hit.sub)}</div>`;
      list.appendChild(a);
    });
  }

  input?.addEventListener('input', () => {
    clearTimeout(timer);
    const q = input.value.trim();
    timer = setTimeout(() => run(q), 280);
  });

  // Pre-fill dari ?q=
  const params = new URLSearchParams(location.search);
  const initial = (params.get('q') || '').trim();
  if (initial && input) {
    input.value = initial;
    run(initial);
  }
})();
