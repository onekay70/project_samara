/* =====================================================================
   SAMARA :: Pengurusan Modul (Super Admin)
   ===================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const body = $('body-modules');
  const jumlah = $('jumlah');

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }

  function toast(msg, ok) {
    const a = $('toast-area');
    if (!a) return alert(msg);
    const t = document.createElement('div');
    t.className = 'toast ' + (ok ? 'toast-ok' : 'toast-err');
    t.textContent = msg;
    a.appendChild(t);
    setTimeout(() => t.remove(), 3200);
  }

  async function load() {
    const r = await fetch('/api/admin/modules', { credentials: 'same-origin' });
    if (!r.ok) {
      body.innerHTML = '<tr><td colspan="5"><div class="empty">Gagal memuat modul.</div></td></tr>';
      return;
    }
    const rows = await r.json();
    jumlah.textContent = String(rows.length);
    if (!rows.length) {
      body.innerHTML = '<tr><td colspan="5"><div class="empty">Tiada modul didaftarkan. Daftarkan dari kod melalui <code>modules::register</code>.</div></td></tr>';
      return;
    }
    body.textContent = '';
    rows.forEach((m) => {
      const tr = document.createElement('tr');
      const menu = m.menu_url
        ? `${esc(m.menu_icon || '')} ${esc(m.menu_title || '')} <code>${esc(m.menu_url)}</code>`
        : '—';
      const status = m.is_enabled
        ? '<span class="badge badge-ok">Aktif</span>'
        : '<span class="badge badge-off">Nyahaktif</span>';
      tr.innerHTML = `
        <td>${esc(m.sort_order)}</td>
        <td><strong>${esc(m.nama)}</strong><div class="meta"><code>${esc(m.kod)}</code> — ${esc(m.keterangan)}</div></td>
        <td>${menu}</td>
        <td>${status}</td>
        <td style="text-align:right">
          <button class="btn btn-sm ${m.is_enabled ? 'btn-secondary' : 'btn-primary'}" data-kod="${esc(m.kod)}" data-on="${m.is_enabled ? '0' : '1'}">
            ${m.is_enabled ? 'Nyahaktifkan' : 'Aktifkan'}
          </button>
        </td>`;
      body.appendChild(tr);
    });
  }

  body?.addEventListener('click', async (e) => {
    const btn = e.target.closest('button[data-kod]');
    if (!btn) return;
    btn.disabled = true;
    const kod = btn.getAttribute('data-kod');
    const on = btn.getAttribute('data-on') === '1';
    try {
      const r = await fetch('/api/admin/modules/' + encodeURIComponent(kod), {
        method: 'PATCH',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ is_enabled: on }),
      });
      const d = await r.json().catch(() => ({}));
      if (!r.ok) { toast(d.ralat || 'Gagal mengemas kini.', false); return; }
      toast(on ? 'Modul diaktifkan.' : 'Modul dinyahaktifkan.', true);
      await load();
    } catch {
      toast('Ralat rangkaian.', false);
    } finally {
      btn.disabled = false;
    }
  });

  load();
})();
