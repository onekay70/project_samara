/* =====================================================================
   SAMARA :: Inventori / Aset (CRUD + carian) — /app-static/js/inventori.js
   ===================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const body = $('body-aset');
  const modal = $('modal-aset');
  const form = $('form-aset');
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

  function openModal(row) {
    editId = row?.id || null;
    $('modal-title').textContent = editId ? 'Kemaskini Aset' : 'Aset Baharu';
    $('modal-sub').textContent = editId ? 'Kemaskini maklumat aset.' : 'Isi maklumat aset inventori.';
    alertEl.className = 'alert';
    alertEl.textContent = '';
    form.reset();
    form.kod.disabled = !!editId;
    if (row) {
      form.kod.value = row.kod || '';
      form.nama.value = row.nama || '';
      form.kategori.value = row.kategori || '';
      form.lokasi.value = row.lokasi || '';
      form.status.value = row.status || 'AKTIF';
      form.kuantiti.value = row.kuantiti ?? 1;
      form.catatan.value = row.catatan || '';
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
    const r = await fetch('/api/inventori/aset?' + q, { credentials: 'same-origin' });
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
      const tr = document.createElement('tr');
      tr.innerHTML = `
        <td><code>${esc(row.kod)}</code></td>
        <td>${esc(row.nama)}</td>
        <td>${esc(row.kategori || '—')}</td>
        <td>${esc(row.lokasi || '—')}</td>
        <td>${esc(row.kuantiti)}</td>
        <td><span class="badge">${esc(row.status)}</span></td>
        <td style="text-align:right">
          <button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">Edit</button>
          <button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button>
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
    a.href = '/api/inventori/aset/export.csv?' + q;
  }
  $('cari')?.addEventListener('input', syncExportHref);
  $('tapis-status')?.addEventListener('change', syncExportHref);
  syncExportHref();

  $('btn-tambah')?.addEventListener('click', () => openModal(null));
  modal?.querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeModal));

  $('btn-simpan')?.addEventListener('click', async () => {
    if (!form.reportValidity()) return;
    const payload = {
      kod: form.kod.value.trim(),
      nama: form.nama.value.trim(),
      kategori: form.kategori.value.trim() || null,
      lokasi: form.lokasi.value.trim() || null,
      status: form.status.value,
      kuantiti: Number(form.kuantiti.value),
      catatan: form.catatan.value.trim() || null,
    };
    const url = editId ? '/api/inventori/aset/' + editId : '/api/inventori/aset';
    const method = editId ? 'PATCH' : 'POST';
    const bodyJson = editId
      ? { nama: payload.nama, kategori: payload.kategori, lokasi: payload.lokasi,
          status: payload.status, kuantiti: payload.kuantiti, catatan: payload.catatan }
      : payload;
    const r = await fetch(url, {
      method, credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(bodyJson),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      alertEl.className = 'alert show alert-error';
      alertEl.textContent = d.ralat || 'Gagal menyimpan.';
      return;
    }
    closeModal();
    toast(editId ? 'Aset dikemaskini.' : 'Aset ditambah.', true);
    load(editId ? page : 1);
  });

  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    if (edit) {
      openModal(cache.get(edit.getAttribute('data-edit')) || null);
      return;
    }
    const del = e.target.closest('[data-del]');
    if (!del) return;
    if (!confirm('Padam aset ini?')) return;
    const r = await fetch('/api/inventori/aset/' + del.getAttribute('data-del'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) { toast('Gagal memadam.', false); return; }
    toast('Aset dipadam.', true);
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
