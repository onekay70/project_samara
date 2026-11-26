(() => {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const body = $('body-clients');
  const whBody = $('body-webhooks');
  const modal = $('modal-client');
  const modalWh = $('modal-wh');
  let selectedId = null;
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) =>
    ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function toast(msg, ok) {
    const a = $('toast-area'); if (!a) return alert(msg);
    const t = document.createElement('div');
    t.className = 'toast ' + (ok ? 'toast-ok' : 'toast-err');
    t.textContent = msg; a.appendChild(t);
    setTimeout(() => t.remove(), 4000);
  }

  async function loadClients() {
    const r = await fetch('/api/admin/integration/clients', { credentials: 'same-origin' });
    if (!r.ok) {
      body.innerHTML = '<tr><td colspan="6"><div class="empty">Gagal memuat (perlu SUPER_ADMIN).</div></td></tr>';
      return;
    }
    const d = await r.json();
    if (!d.data?.length) {
      body.innerHTML = '<tr><td colspan="6"><div class="empty">Tiada klien.</div></td></tr>';
      return;
    }
    body.innerHTML = d.data.map((c) => `<tr>
      <td><code>${esc(c.kod)}</code></td>
      <td>${esc(c.nama)}</td>
      <td><code>${esc(c.api_key_hint)}</code></td>
      <td style="font-size:12px;">${esc((c.skop || []).join(', '))}</td>
      <td>${c.is_enabled ? '● Aktif' : '○ Off'}</td>
      <td style="text-align:right;">
        <button type="button" class="btn btn-sm btn-secondary" data-wh="${esc(c.id)}" data-kod="${esc(c.kod)}">Webhook</button>
        <button type="button" class="btn btn-sm btn-danger" data-del="${esc(c.id)}">Padam</button>
      </td></tr>`).join('');
  }

  async function loadWebhooks(id, kod) {
    selectedId = id;
    $('webhook-panel').hidden = false;
    $('wh-client').textContent = kod || id;
    const r = await fetch('/api/admin/integration/clients/' + id + '/webhooks', {
      credentials: 'same-origin',
    });
    if (!r.ok) {
      whBody.innerHTML = '<tr><td colspan="4"><div class="empty">Gagal memuat webhook.</div></td></tr>';
      return;
    }
    const d = await r.json();
    if (!d.data?.length) {
      whBody.innerHTML = '<tr><td colspan="4"><div class="empty">Tiada webhook.</div></td></tr>';
      return;
    }
    whBody.innerHTML = d.data.map((w) => `<tr>
      <td style="font-size:12px;word-break:break-all;">${esc(w.url)}</td>
      <td style="font-size:12px;">${esc((w.events || []).join(', '))}</td>
      <td>${w.is_enabled ? '●' : '○'}</td>
      <td style="text-align:right;">
        <button type="button" class="btn btn-sm btn-danger" data-del-wh="${esc(w.id)}">Padam</button>
      </td></tr>`).join('');
  }

  $('btn-tambah')?.addEventListener('click', () => {
    $('form-client').reset();
    $('mc-alert').className = 'alert';
    modal.classList.add('show');
  });
  modal?.querySelectorAll('[data-close]').forEach((b) =>
    b.addEventListener('click', () => modal.classList.remove('show')));
  modalWh?.querySelectorAll('[data-close-wh]').forEach((b) =>
    b.addEventListener('click', () => modalWh.classList.remove('show')));

  $('btn-simpan-client')?.addEventListener('click', async () => {
    const form = $('form-client');
    if (!form.reportValidity()) return;
    const skopRaw = form.skop.value.trim();
    const skop = skopRaw
      ? skopRaw.split(',').map((s) => s.trim()).filter(Boolean)
      : [];
    const r = await fetch('/api/admin/integration/clients', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        kod: form.kod.value.trim(),
        nama: form.nama.value.trim(),
        skop,
      }),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      $('mc-alert').className = 'alert show alert-error';
      $('mc-alert').textContent = d.ralat || 'Gagal mencipta.';
      return;
    }
    modal.classList.remove('show');
    const banner = $('key-banner');
    banner.hidden = false;
    banner.className = 'alert show alert-ok';
    banner.innerHTML = `<strong>API key (sekali sahaja):</strong>
      <code style="user-select:all;">${esc(d.api_key)}</code>
      <div class="meta" style="margin-top:6px;">${esc(d.amaran || '')}</div>`;
    toast('Klien dicipta. Simpan API key sekarang.', true);
    loadClients();
  });

  $('btn-tambah-wh')?.addEventListener('click', () => {
    if (!selectedId) { toast('Pilih klien dahulu.', false); return; }
    $('form-wh').reset();
    $('mw-alert').className = 'alert';
    modalWh.classList.add('show');
  });

  $('btn-simpan-wh')?.addEventListener('click', async () => {
    const form = $('form-wh');
    if (!form.reportValidity() || !selectedId) return;
    const events = form.events.value.trim()
      ? form.events.value.split(',').map((s) => s.trim()).filter(Boolean)
      : [];
    const r = await fetch('/api/admin/integration/clients/' + selectedId + '/webhooks', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        url: form.url.value.trim(),
        events,
        secret: form.secret.value.trim() || null,
      }),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      $('mw-alert').className = 'alert show alert-error';
      $('mw-alert').textContent = d.ralat || 'Gagal.';
      return;
    }
    modalWh.classList.remove('show');
    toast('Webhook ditambah.', true);
    loadWebhooks(selectedId, $('wh-client').textContent);
  });

  body?.addEventListener('click', async (e) => {
    const wh = e.target.closest('[data-wh]');
    if (wh) {
      loadWebhooks(wh.getAttribute('data-wh'), wh.getAttribute('data-kod'));
      return;
    }
    const del = e.target.closest('[data-del]');
    if (!del || !confirm('Padam klien ini?')) return;
    const r = await fetch('/api/admin/integration/clients/' + del.getAttribute('data-del'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) { toast('Gagal memadam.', false); return; }
    toast('Klien dipadam.', true);
    $('webhook-panel').hidden = true;
    loadClients();
  });

  whBody?.addEventListener('click', async (e) => {
    const del = e.target.closest('[data-del-wh]');
    if (!del || !confirm('Padam webhook?')) return;
    const r = await fetch('/api/admin/integration/webhooks/' + del.getAttribute('data-del-wh'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) { toast('Gagal memadam.', false); return; }
    toast('Webhook dipadam.', true);
    loadWebhooks(selectedId, $('wh-client').textContent);
  });

  loadClients();
})();
