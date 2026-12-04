(() => {
  'use strict';
  const API = '/api/dokumen';
  const $ = (id) => document.getElementById(id);
  const body = $('body-rekod'), modal = $('modal-rekod'), form = $('form-rekod'), alertEl = $('modal-alert');
  let page = 1, perPage = 10, editId = null, bolehUrus = false;
  const cache = new Map();
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[c]));
  function safeHref(u) {
    try {
      const x = new URL(String(u), location.origin);
      if (x.protocol === 'https:' || x.protocol === 'http:') return x.href;
    } catch (_) { /* ignore */ }
    return '';
  }
  function toast(msg, ok) {
    const a = $('toast-area'); if (!a) return alert(msg);
    const t = document.createElement('div'); t.className = 'toast ' + (ok ? 'toast-ok' : 'toast-err'); t.textContent = msg;
    a.appendChild(t); setTimeout(() => t.remove(), 3000);
  }
  function openModal(row) {
    if (!bolehUrus && !row) { toast('Tiada kebenaran urus.', false); return; }
    editId = row?.id || null;
    $('modal-title').textContent = editId ? 'Kemaskini Dokumen' : 'Dokumen Baharu';
    alertEl.className = 'alert'; alertEl.textContent = '';
    form.reset();
    if (row) {
      form.tajuk.value = row.tajuk || ''; form.keterangan.value = row.keterangan || '';
      form.fail_nama.value = row.fail_nama || ''; form.fail_url.value = row.fail_url || '';
      form.skop.value = row.skop || 'DALAMAN'; form.status.value = row.status || 'DRAF';
    }
    modal.classList.add('show');
  }
  function closeModal() { modal.classList.remove('show'); }
  async function load(p) {
    page = p || page;
    const q = new URLSearchParams({ page: String(page), per_page: String(perPage), q: $('cari').value.trim(), status: $('tapis-status').value, skop: $('tapis-skop')?.value || '' });
    const r = await fetch(API + '?' + q, { credentials: 'same-origin' });
    if (!r.ok) { body.innerHTML = '<tr><td colspan="5"><div class="empty">Gagal memuat.</div></td></tr>'; return; }
    const d = await r.json();
    bolehUrus = !!d.boleh_urus;
    if ($('btn-tambah')) $('btn-tambah').hidden = !bolehUrus;
    document.querySelectorAll('.filter-pegawai').forEach((el) => { el.hidden = !bolehUrus; });
    if ($('page-desc-awam')) $('page-desc-awam').hidden = bolehUrus;
    if ($('page-desc-pegawai')) $('page-desc-pegawai').hidden = !bolehUrus;
    $('jumlah').textContent = String(d.total ?? 0);
    window.samaraPager?.render({ infoEl: $('page-info'), btnsEl: $('page-btns'), page: d.page, total: d.total, per_page: d.per_page, total_pages: d.total_pages, onPage: (n) => load(n), onPerPage: (n) => { perPage = n; load(1); } });
    if (!d.data?.length) { body.innerHTML = '<tr><td colspan="5"><div class="empty">Tiada rekod.</div></td></tr>'; return; }
    body.textContent = ''; cache.clear();
    d.data.forEach((row) => {
      cache.set(row.id, row);
      const href = row.fail_url ? safeHref(row.fail_url) : '';
      const link = href
        ? `<a href="${esc(href)}" target="_blank" rel="noopener noreferrer">Buka</a>`
        : (row.fail_url ? 'Pautan tidak selamat' : '—');
      const actions = bolehUrus
        ? `<button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">Edit</button>
           <button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button>`
        : '—';
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${esc(row.tajuk)}</td><td>${esc(row.skop)}</td><td><span class="badge">${esc(row.status)}</span></td><td>${link}</td>
        <td style="text-align:right">${actions}</td>`;
      body.appendChild(tr);
    });
  }
  $('btn-tambah')?.addEventListener('click', () => openModal(null));
  modal?.querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeModal));
  $('btn-simpan')?.addEventListener('click', async () => {
    if (!form.reportValidity()) return;
    const payload = {
      tajuk: form.tajuk.value.trim(), keterangan: form.keterangan.value.trim() || null,
      fail_nama: form.fail_nama.value.trim() || null, fail_url: form.fail_url.value.trim() || null,
      skop: form.skop.value, status: form.status.value,
    };
    const r = await fetch(editId ? API + '/' + editId : API, { method: editId ? 'PATCH' : 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) { alertEl.className = 'alert show alert-error'; alertEl.textContent = d.ralat || 'Gagal.'; return; }
    closeModal(); toast('Disimpan.', true); load(editId ? page : 1);
  });
  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]'); if (edit) { openModal(cache.get(edit.getAttribute('data-edit'))); return; }
    const del = e.target.closest('[data-del]'); if (!del || !confirm('Padam?')) return;
    const r = await fetch(API + '/' + del.getAttribute('data-del'), { method: 'DELETE', credentials: 'same-origin' });
    if (!r.ok && r.status !== 204) { toast('Gagal padam.', false); return; }
    toast('Dipadam.', true); load(page);
  });
  let t; $('cari')?.addEventListener('input', () => { clearTimeout(t); t = setTimeout(() => load(1), 300); });
  $('tapis-status')?.addEventListener('change', () => load(1));
  $('tapis-skop')?.addEventListener('change', () => load(1));
  load(1);
})();
