/* =====================================================================
   SAMARA :: Peminjaman Aset (CRUD + carian) — /app-static/js/peminjaman.js
   ===================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const body = $('body-pinjam');
  const modal = $('modal-pinjam');
  const form = $('form-pinjam');
  const alertEl = $('modal-alert');
  let page = 1;
  let perPage = 10;
  let editId = null;
  const cache = new Map();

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
    setTimeout(() => t.remove(), 3000);
  }

  function fmtDate(d) {
    if (!d) return '—';
    return String(d).slice(0, 10);
  }

  async function loadAsetOptions() {
    const sel = $('sel-aset');
    sel.innerHTML = '<option value="">— Pilih aset aktif —</option>';
    const r = await fetch('/api/peminjaman/aset-tersedia', { credentials: 'same-origin' });
    if (!r.ok) return;
    const rows = await r.json();
    rows.forEach((a) => {
      const o = document.createElement('option');
      o.value = a.id;
      o.textContent = `${a.kod} — ${a.nama}`;
      sel.appendChild(o);
    });
  }

  async function openModal(row) {
    editId = row?.id || null;
    $('modal-title').textContent = editId ? 'Kemaskini Peminjaman' : 'Pinjam Baharu';
    $('modal-sub').textContent = editId
      ? 'Kemaskini maklumat pinjaman aktif.'
      : 'Pilih aset aktif dan isi maklumat peminjam.';
    alertEl.className = 'alert';
    alertEl.textContent = '';
    form.reset();

    const createOnly = !editId;
    $('field-aset').hidden = !createOnly;
    $('field-aset-label').hidden = createOnly;
    form.aset_id.required = createOnly;
    form.tarikh_pinjam.disabled = !!editId;

    if (editId) {
      $('aset-label').value = `${row.aset_kod} — ${row.aset_nama}`;
      form.peminjam.value = row.peminjam || '';
      form.jabatan.value = row.jabatan || '';
      form.tarikh_pinjam.value = fmtDate(row.tarikh_pinjam);
      form.tarikh_jangka_pulang.value = row.tarikh_jangka_pulang
        ? fmtDate(row.tarikh_jangka_pulang) : '';
      form.catatan.value = row.catatan || '';
    } else {
      await loadAsetOptions();
      const today = new Date().toISOString().slice(0, 10);
      form.tarikh_pinjam.value = today;
    }
    modal.classList.add('show');
  }

  function closeModal() { modal.classList.remove('show'); }

  async function load(p) {
    page = p || page;
    const q = new URLSearchParams({
      page: String(page),
      per_page: String(perPage),
      q: $('cari').value.trim(),
      status: $('tapis-status').value,
    });
    const r = await fetch('/api/peminjaman?' + q, { credentials: 'same-origin' });
    if (!r.ok) {
      body.innerHTML = '<tr><td colspan="7"><div class="empty">Gagal memuat data.</div></td></tr>';
      return;
    }
    const d = await r.json();
    $('jumlah').textContent = String(d.total ?? 0);
    if (window.samaraPager) {
      window.samaraPager.render({
        infoEl: $('page-info'),
        btnsEl: $('page-btns'),
        page: d.page,
        total: d.total,
        per_page: d.per_page,
        total_pages: d.total_pages,
        onPage: (n) => load(n),
        onPerPage: (n) => { perPage = n; load(1); },
      });
    }
    if (!d.data?.length) {
      body.innerHTML = '<tr><td colspan="7"><div class="empty">Tiada rekod.</div></td></tr>';
      return;
    }
    body.textContent = '';
    cache.clear();
    d.data.forEach((row) => {
      cache.set(row.id, row);
      const aktif = row.status === 'DIPINJAM';
      const tr = document.createElement('tr');
      tr.innerHTML = `
        <td><code>${esc(row.aset_kod)}</code><div class="meta">${esc(row.aset_nama)}</div></td>
        <td>${esc(row.peminjam)}</td>
        <td>${esc(row.jabatan || '—')}</td>
        <td>${esc(fmtDate(row.tarikh_pinjam))}</td>
        <td>${esc(fmtDate(row.tarikh_jangka_pulang))}</td>
        <td><span class="badge">${esc(row.status)}</span></td>
        <td style="text-align:right">
          ${aktif ? `<button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">Edit</button>
                     <button type="button" class="btn btn-sm btn-primary" data-pulang="${esc(row.id)}">Pulang</button>
                     <button type="button" class="btn btn-sm btn-danger" data-batal="${esc(row.id)}">Batal</button>`
                  : `<button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button>`}
        </td>`;
      body.appendChild(tr);
    });
  }

  function syncExportHref() {
    const a = $('btn-export');
    if (!a) return;
    const q = new URLSearchParams({
      q: $('cari')?.value.trim() || '',
      status: $('tapis-status')?.value || '',
    });
    a.href = '/api/peminjaman/export.csv?' + q;
  }
  $('cari')?.addEventListener('input', syncExportHref);
  $('tapis-status')?.addEventListener('change', syncExportHref);
  syncExportHref();

  $('btn-tambah')?.addEventListener('click', () => openModal(null));
  modal?.querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeModal));

  $('btn-simpan')?.addEventListener('click', async () => {
    if (!form.reportValidity()) return;
    const payloadCreate = {
      aset_id: form.aset_id.value,
      peminjam: form.peminjam.value.trim(),
      jabatan: form.jabatan.value.trim() || null,
      tarikh_pinjam: form.tarikh_pinjam.value || null,
      tarikh_jangka_pulang: form.tarikh_jangka_pulang.value || null,
      catatan: form.catatan.value.trim() || null,
    };
    const payloadUpdate = {
      peminjam: form.peminjam.value.trim(),
      jabatan: form.jabatan.value.trim() || null,
      tarikh_jangka_pulang: form.tarikh_jangka_pulang.value || null,
      catatan: form.catatan.value.trim() || null,
    };
    const url = editId ? '/api/peminjaman/' + editId : '/api/peminjaman';
    const method = editId ? 'PATCH' : 'POST';
    const r = await fetch(url, {
      method, credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(editId ? payloadUpdate : payloadCreate),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      alertEl.className = 'alert show alert-error';
      alertEl.textContent = d.ralat || 'Gagal menyimpan.';
      return;
    }
    closeModal();
    toast(editId ? 'Peminjaman dikemaskini.' : 'Peminjaman direkod.', true);
    load(editId ? page : 1);
  });

  async function patchStatus(id, status, confirmMsg) {
    if (!confirm(confirmMsg)) return;
    const r = await fetch('/api/peminjaman/' + id, {
      method: 'PATCH', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ status }),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) { toast(d.ralat || 'Gagal mengemas kini.', false); return; }
    toast(status === 'DIPULANGKAN' ? 'Aset dipulangkan.' : 'Peminjaman dibatalkan.', true);
    load(page);
  }

  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    if (edit) {
      openModal(cache.get(edit.getAttribute('data-edit')) || null);
      return;
    }
    const pulang = e.target.closest('[data-pulang]');
    if (pulang) {
      await patchStatus(pulang.getAttribute('data-pulang'), 'DIPULANGKAN', 'Tandakan aset sebagai dipulangkan?');
      return;
    }
    const batal = e.target.closest('[data-batal]');
    if (batal) {
      await patchStatus(batal.getAttribute('data-batal'), 'DIBATALKAN', 'Batalkan pinjaman ini? Aset akan kembali AKTIF.');
      return;
    }
    const del = e.target.closest('[data-del]');
    if (!del) return;
    if (!confirm('Padam rekod peminjaman ini?')) return;
    const r = await fetch('/api/peminjaman/' + del.getAttribute('data-del'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) {
      const d = await r.json().catch(() => ({}));
      toast(d.ralat || 'Gagal memadam.', false);
      return;
    }
    toast('Rekod dipadam.', true);
    load(page);
  });

  let t;
  $('cari')?.addEventListener('input', () => {
    clearTimeout(t);
    t = setTimeout(() => load(1), 300);
  });
  $('tapis-status')?.addEventListener('change', () => load(1));

  load(1);
})();
