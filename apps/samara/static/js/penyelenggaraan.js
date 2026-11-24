(() => {
  'use strict';
  const API = '/api/penyelenggaraan';
  const $ = (id) => document.getElementById(id);
  const body = $('body-rekod'), modal = $('modal-rekod'), form = $('form-rekod'), alertEl = $('modal-alert');
  let page = 1, perPage = 10, editId = null;
  const cache = new Map();
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[c]));
  function toast(msg, ok) {
    const a = $('toast-area'); if (!a) return alert(msg);
    const t = document.createElement('div'); t.className = 'toast ' + (ok ? 'toast-ok' : 'toast-err'); t.textContent = msg;
    a.appendChild(t); setTimeout(() => t.remove(), 3000);
  }
  async function loadAset() {
    const r = await fetch(API + '/aset-pilihan', { credentials: 'same-origin' });
    if (!r.ok) return;
    const rows = await r.json();
    const sel = form.aset_id;
    const cur = sel.value;
    sel.innerHTML = '<option value="">— Tiada —</option>';
    rows.forEach((a) => {
      const o = document.createElement('option');
      o.value = a.id; o.textContent = `${a.kod} — ${a.nama}`;
      sel.appendChild(o);
    });
    if (cur) sel.value = cur;
  }
  function openModal(row) {
    editId = row?.id || null;
    $('modal-title').textContent = editId ? 'Kemaskini' : 'Rekod Baharu';
    alertEl.className = 'alert'; alertEl.textContent = '';
    form.reset();
    loadAset().then(() => {
      if (row) {
        form.tajuk.value = row.tajuk || '';
        form.aset_id.value = row.aset_id || '';
        form.jenis.value = row.jenis || 'PEMBAIKAN';
        form.status.value = row.status || 'DIRANCANG';
        form.tarikh_jadual.value = row.tarikh_jadual || '';
        form.tarikh_siap.value = row.tarikh_siap || '';
        form.kos.value = row.kos ?? '';
        form.catatan.value = row.catatan || '';
      }
    });
    modal.classList.add('show');
  }
  function closeModal() { modal.classList.remove('show'); }
  async function load(p) {
    page = p || page;
    const q = new URLSearchParams({ page: String(page), per_page: String(perPage), q: $('cari').value.trim(), status: $('tapis-status').value, jenis: $('tapis-jenis')?.value || '' });
    const r = await fetch(API + '?' + q, { credentials: 'same-origin' });
    if (!r.ok) { body.innerHTML = '<tr><td colspan="5"><div class="empty">Gagal memuat.</div></td></tr>'; return; }
    const d = await r.json();
    $('jumlah').textContent = String(d.total ?? 0);
    window.samaraPager?.render({ infoEl: $('page-info'), btnsEl: $('page-btns'), page: d.page, total: d.total, per_page: d.per_page, total_pages: d.total_pages, onPage: (n) => load(n), onPerPage: (n) => { perPage = n; load(1); } });
    if (!d.data?.length) { body.innerHTML = '<tr><td colspan="5"><div class="empty">Tiada rekod.</div></td></tr>'; return; }
    body.textContent = ''; cache.clear();
    d.data.forEach((row) => {
      cache.set(row.id, row);
      const aset = row.aset_kod ? `${row.aset_kod}` : '—';
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${esc(row.tajuk)}</td><td><code>${esc(aset)}</code></td><td>${esc(row.jenis)}</td><td><span class="badge">${esc(row.status)}</span></td>
        <td style="text-align:right"><button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">Edit</button>
        <button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button></td>`;
      body.appendChild(tr);
    });
  }
  $('btn-tambah')?.addEventListener('click', () => openModal(null));
  modal?.querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeModal));
  $('btn-simpan')?.addEventListener('click', async () => {
    if (!form.reportValidity()) return;
    const payload = {
      tajuk: form.tajuk.value.trim(),
      aset_id: form.aset_id.value || null,
      jenis: form.jenis.value,
      status: form.status.value,
      tarikh_jadual: form.tarikh_jadual.value || null,
      tarikh_siap: form.tarikh_siap.value || null,
      kos: form.kos.value === '' ? null : Number(form.kos.value),
      catatan: form.catatan.value.trim() || null,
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
  $('tapis-jenis')?.addEventListener('change', () => load(1));
  load(1);
})();
