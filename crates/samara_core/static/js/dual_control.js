(() => {
  const $ = (id) => document.getElementById(id);
  let tab = 'pending';

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }

  function labelKod(kod) {
    const m = {
      'audit.purge': 'Purge audit/mail',
      'registry.retention_lupus': 'Lupus retensi registry',
      'system.retention_run': 'Jalankan penahanan automatik',
    };
    return m[kod] || kod;
  }

  function ringkas(payload, kod) {
    if (!payload || typeof payload !== 'object') return '—';
    if (kod === 'audit.purge') {
      return `${payload.days ?? '?'} hari · ${payload.target || 'both'}`;
    }
    if (kod === 'registry.retention_lupus') {
      return `modul ${payload.kod || '?'}`;
    }
    return JSON.stringify(payload).slice(0, 80);
  }

  function fmt(ts) {
    if (!ts) return '—';
    try { return new Date(ts).toLocaleString('ms-MY'); } catch { return esc(ts); }
  }

  async function jfetch(url, opts) {
    const r = await fetch(url, { credentials: 'same-origin', ...opts });
    const data = await r.json().catch(() => ({}));
    return { ok: r.ok, status: r.status, data };
  }

  async function load() {
    const msg = $('dc-msg');
    msg.textContent = 'Memuat…';
    const q = tab === 'all' ? '?status=all' : '';
    const { ok, data } = await jfetch('/api/admin/dual-control' + q);
    if (!ok) {
      msg.textContent = (data && data.ralat) || 'Gagal muat.';
      return;
    }
    const on = !!data.dual_control_enabled;
    const flag = $('dc-flag');
    flag.textContent = on ? 'Dual-control AKTIF' : 'Dual-control nyahaktif (bypass)';
    flag.className = 'tag' + (on ? ' tag-ok' : '');
    $('tbl-title').textContent = tab === 'all' ? 'Sejarah' : 'Menunggu kelulusan';
    const items = data.items || [];
    const body = $('dc-body');
    if (!items.length) {
      body.innerHTML = `<tr><td colspan="6" class="meta">Tiada rekod.</td></tr>`;
      msg.textContent = '';
      return;
    }
    body.innerHTML = items.map((it) => {
      const pending = it.status === 'PENDING';
      const actions = pending
        ? `<button type="button" class="btn btn-primary btn-sm" data-approve="${esc(it.id)}">Lulus</button>
           <button type="button" class="btn btn-ghost btn-sm" data-reject="${esc(it.id)}">Tolak</button>`
        : `<span class="tag">${esc(it.status)}</span>`;
      return `<tr>
        <td>${esc(labelKod(it.action_kod))}</td>
        <td class="meta">${esc(ringkas(it.payload, it.action_kod))}</td>
        <td>${esc(it.requested_by_emel || it.requested_by)}</td>
        <td class="meta">${fmt(it.requested_at)}</td>
        <td class="meta">${pending ? fmt(it.expires_at) : esc(it.status)}${it.approved_by_emel ? '<br>' + esc(it.approved_by_emel) : ''}</td>
        <td style="white-space:nowrap;">${actions}</td>
      </tr>`;
    }).join('');
    msg.textContent = `${items.length} rekod`;
  }

  document.querySelectorAll('[data-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      tab = btn.getAttribute('data-tab') || 'pending';
      document.querySelectorAll('[data-tab]').forEach((b) => {
        b.classList.toggle('active', b === btn);
        b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
      });
      load();
    });
  });

  $('btn-refresh')?.addEventListener('click', load);

  $('dc-body')?.addEventListener('click', async (e) => {
    const t = e.target;
    if (!(t instanceof HTMLElement)) return;
    const approveId = t.getAttribute('data-approve');
    const rejectId = t.getAttribute('data-reject');
    const msg = $('dc-msg');
    if (approveId) {
      if (!confirm('Lulus dan laksanakan permintaan ini?')) return;
      msg.textContent = 'Meluluskan…';
      const { ok, data } = await jfetch(`/api/admin/dual-control/${approveId}/approve`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: '{}',
      });
      msg.textContent = ok ? 'Dilaksanakan.' : ((data && data.ralat) || 'Gagal.');
      load();
      return;
    }
    if (rejectId) {
      const note = window.prompt('Nota penolakan (pilihan):') || '';
      msg.textContent = 'Menolak…';
      const { ok, data } = await jfetch(`/api/admin/dual-control/${rejectId}/reject`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ note: note || null }),
      });
      msg.textContent = ok ? 'Ditolak.' : ((data && data.ralat) || 'Gagal.');
      load();
    }
  });

  (async () => {
    const { ok } = await jfetch('/api/auth/me');
    if (!ok) { location.href = '/login'; return; }
    load();
  })();
})();
