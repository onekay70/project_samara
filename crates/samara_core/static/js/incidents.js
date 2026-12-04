(() => {
  const $ = (id) => document.getElementById(id);
  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }
  async function jfetch(url, opts) {
    const r = await fetch(url, { credentials: 'same-origin', ...opts });
    const data = await r.json().catch(() => ({}));
    return { ok: r.ok, data };
  }

  async function load() {
    const st = $('filter-status')?.value || '';
    const q = st ? `?status=${encodeURIComponent(st)}` : '';
    const { ok, data } = await jfetch('/api/admin/incidents' + q);
    const body = $('inc-body');
    if (!ok) {
      body.innerHTML = `<tr><td colspan="6" class="meta">${esc(data.ralat || 'Gagal')}</td></tr>`;
      return;
    }
    const items = data.items || [];
    if (!items.length) {
      body.innerHTML = `<tr><td colspan="6" class="meta">Tiada insiden.</td></tr>`;
      return;
    }
    body.innerHTML = items.map((it) => {
      const dl = it.deadline || {};
      let pdp = '—';
      if (it.pdp_dimaklum_pada) pdp = 'Dimaklum';
      else if (dl.pdp_overdue) pdp = '<span class="tag" style="color:var(--danger)">Lewat</span>';
      else pdp = 'Belum';
      return `<tr>
        <td><strong>${esc(it.kod)}</strong></td>
        <td>${esc(it.tajuk)}<div class="meta">${esc(it.kategori)}</div></td>
        <td>${esc(it.tahap)}</td>
        <td><span class="tag">${esc(it.status)}</span></td>
        <td>${pdp}</td>
        <td style="white-space:nowrap;">
          <button type="button" class="btn btn-secondary btn-sm" data-advance="${esc(it.id)}" data-status="${esc(it.status)}">Kemaskini</button>
          <button type="button" class="btn btn-ghost btn-sm" data-pdp="${esc(it.id)}">Tanda PDP</button>
        </td>
      </tr>`;
    }).join('');
  }

  const NEXT = {
    DILAPOR: 'SIASATAN',
    SIASATAN: 'DIKONTAIN',
    DIKONTAIN: 'DIPERAKU',
    DIPERAKU: 'DITUTUP',
  };

  $('btn-create')?.addEventListener('click', async () => {
    const msg = $('create-msg');
    msg.textContent = 'Menyimpan…';
    const bil = $('bilangan_subjek').value;
    const { ok, data } = await jfetch('/api/admin/incidents', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        tajuk: $('tajuk').value.trim(),
        keterangan: $('keterangan').value.trim(),
        kategori: $('kategori').value,
        tahap: $('tahap').value,
        data_terjejas: $('data_terjejas').value.trim() || null,
        bilangan_subjek: bil === '' ? null : Number(bil),
      }),
    });
    msg.textContent = ok ? `Didaftar: ${data.kod}` : (data.ralat || 'Gagal');
    if (ok) {
      $('tajuk').value = '';
      $('keterangan').value = '';
      load();
    }
  });

  $('filter-status')?.addEventListener('change', load);

  $('inc-body')?.addEventListener('click', async (e) => {
    const t = e.target;
    if (!(t instanceof HTMLElement)) return;
    const pdpId = t.getAttribute('data-pdp');
    const advId = t.getAttribute('data-advance');
    if (pdpId) {
      if (!confirm('Tanda Pesuruhjaya PDP telah dimaklumkan sekarang?')) return;
      await jfetch(`/api/admin/incidents/${pdpId}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ pdp_dimaklum: 'now', nota: 'PDP dimaklumkan' }),
      });
      load();
      return;
    }
    if (advId) {
      const cur = t.getAttribute('data-status') || 'DILAPOR';
      const next = NEXT[cur];
      if (!next) {
        alert('Status sudah DITUTUP / tiada langkah seterusnya.');
        return;
      }
      const nota = window.prompt(`Kemaskini status → ${next}. Nota:`, '') || `Status → ${next}`;
      await jfetch(`/api/admin/incidents/${advId}`, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ status: next, nota }),
      });
      load();
    }
  });

  (async () => {
    const { ok } = await jfetch('/api/auth/me');
    if (!ok) { location.href = '/login'; return; }
    load();
  })();
})();
