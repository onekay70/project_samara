(() => {
  'use strict';
  const API = '/api/aduan';
  const $ = (id) => document.getElementById(id);
  const body = $('body-rekod'), modal = $('modal-rekod'), form = $('form-rekod'), alertEl = $('modal-alert');
  let page = 1, perPage = 10, editId = null;
  let bolehUrus = false, bolehHantar = false, sayaId = null;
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

  function setUrusFields(show) {
    document.querySelectorAll('.field-urus').forEach((el) => { el.hidden = !show; });
  }

  function bolehEdit(row) {
    if (bolehUrus) return true;
    return !!bolehHantar && row && row.status === 'BARU' && row.created_by === sayaId;
  }

  function bolehPadam(row) {
    return bolehEdit(row);
  }

  async function loadTindakan(id) {
    const box = $('tindakan-box'), list = $('tindakan-list');
    if (!box || !list || !id) { if (box) box.hidden = true; return; }
    const r = await fetch(API + '/' + id + '/tindakan', { credentials: 'same-origin' });
    if (!r.ok) { box.hidden = true; return; }
    const d = await r.json();
    const rows = d.data || [];
    if (!rows.length) { box.hidden = true; return; }
    box.hidden = false;
    list.innerHTML = rows.map((t) => {
      const dari = t.dari_status ? esc(t.dari_status) + ' → ' : '';
      const note = t.catatan ? ` — ${esc(t.catatan)}` : '';
      const when = t.created_at ? new Date(t.created_at).toLocaleString('ms-MY') : '';
      return `<li style="padding:6px 0;border-bottom:1px solid var(--border);"><strong>${dari}${esc(t.ke_status)}</strong>${note}<div style="font-size:11px;color:var(--text-3);">${when}</div></li>`;
    }).join('');
  }

  function openModal(row) {
    if (!row && !bolehHantar) { toast('Tiada kebenaran menghantar aduan.', false); return; }
    if (row && !bolehEdit(row) && !bolehUrus) {
      // Lihat sahaja
    }
    editId = row?.id || null;
    $('modal-title').textContent = editId ? (bolehEdit(row) ? 'Kemaskini Aduan' : 'Lihat Aduan') : 'Aduan Baharu';
    if ($('modal-sub')) {
      $('modal-sub').textContent = bolehUrus
        ? 'Pegawai: kemaskini status & balasan.'
        : 'Hantar aduan anda. Boleh edit/batal selagi status BARU.';
    }
    alertEl.className = 'alert'; alertEl.textContent = '';
    form.reset();
    setUrusFields(!!bolehUrus && !!editId);

    const editable = !row || bolehEdit(row);
    ['tajuk', 'perihal', 'kategori', 'lampiran_nama', 'lampiran_url'].forEach((n) => {
      if (form[n]) form[n].disabled = !editable;
    });
    $('btn-simpan').hidden = !editable && !!row;

    if (row) {
      form.tajuk.value = row.tajuk || ''; form.perihal.value = row.perihal || '';
      form.kategori.value = row.kategori || 'LAIN';
      form.lampiran_nama.value = row.lampiran_nama || '';
      form.lampiran_url.value = row.lampiran_url || '';
      if (form.status) form.status.value = row.status || 'BARU';
      if (form.balasan) form.balasan.value = row.balasan || '';
      loadTindakan(row.id);
    } else {
      $('tindakan-box').hidden = true;
    }
    modal.classList.add('show');
  }

  function closeModal() { modal.classList.remove('show'); }

  async function load(p) {
    page = p || page;
    const q = new URLSearchParams({
      page: String(page), per_page: String(perPage),
      q: $('cari').value.trim(), status: $('tapis-status').value,
    });
    const r = await fetch(API + '?' + q, { credentials: 'same-origin' });
    if (!r.ok) {
      body.innerHTML = '<tr><td colspan="5"><div class="empty">Gagal memuat.</div></td></tr>';
      return;
    }
    const d = await r.json();
    bolehUrus = !!d.boleh_urus;
    bolehHantar = !!d.boleh_hantar;
    sayaId = d.saya_id || null;
    if ($('btn-tambah')) $('btn-tambah').hidden = !bolehHantar;
    if ($('page-desc-awam')) $('page-desc-awam').hidden = bolehUrus;
    if ($('page-desc-pegawai')) $('page-desc-pegawai').hidden = !bolehUrus;

    $('jumlah').textContent = String(d.total ?? 0);
    window.samaraPager?.render({
      infoEl: $('page-info'), btnsEl: $('page-btns'),
      page: d.page, total: d.total, per_page: d.per_page, total_pages: d.total_pages,
      onPage: (n) => load(n), onPerPage: (n) => { perPage = n; load(1); },
    });
    if (!d.data?.length) {
      body.innerHTML = '<tr><td colspan="5"><div class="empty">Tiada rekod.</div></td></tr>';
      return;
    }
    body.textContent = ''; cache.clear();
    d.data.forEach((row) => {
      cache.set(row.id, row);
      const href = row.lampiran_url ? safeHref(row.lampiran_url) : '';
      const lamp = href
        ? `<a href="${esc(href)}" target="_blank" rel="noopener noreferrer">${esc(row.lampiran_nama || 'Pautan')}</a>`
        : (row.lampiran_url ? esc(row.lampiran_nama || 'Pautan tidak selamat') : '—');
      let actions = `<button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">${bolehEdit(row) ? 'Edit' : 'Lihat'}</button>`;
      if (bolehPadam(row)) {
        actions += ` <button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button>`;
      }
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${esc(row.tajuk)}</td><td>${esc(row.kategori)}</td><td><span class="badge">${esc(row.status)}</span></td><td>${lamp}</td>
        <td style="text-align:right">${actions}</td>`;
      body.appendChild(tr);
    });
  }

  $('btn-tambah')?.addEventListener('click', () => openModal(null));
  modal?.querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeModal));

  $('btn-simpan')?.addEventListener('click', async () => {
    if (!form.reportValidity()) return;
    let payload = {
      tajuk: form.tajuk.value.trim(),
      perihal: form.perihal.value.trim(),
      kategori: form.kategori.value,
      lampiran_nama: form.lampiran_nama.value.trim() || null,
      lampiran_url: form.lampiran_url.value.trim() || null,
    };
    if (editId && bolehUrus) {
      payload.status = form.status.value;
      payload.balasan = form.balasan.value.trim() || null;
    }
    const r = await fetch(editId ? API + '/' + editId : API, {
      method: editId ? 'PATCH' : 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      alertEl.className = 'alert show alert-error';
      alertEl.textContent = d.ralat || 'Gagal.';
      return;
    }
    closeModal();
    toast('Disimpan.', true);
    load(editId ? page : 1);
  });

  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    if (edit) { openModal(cache.get(edit.getAttribute('data-edit'))); return; }
    const del = e.target.closest('[data-del]');
    if (!del || !confirm('Padam aduan ini?')) return;
    const r = await fetch(API + '/' + del.getAttribute('data-del'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) { toast('Gagal padam.', false); return; }
    toast('Dipadam.', true); load(page);
  });

  let t;
  $('cari')?.addEventListener('input', () => { clearTimeout(t); t = setTimeout(() => load(1), 300); });
  $('tapis-status')?.addEventListener('change', () => load(1));
  window.addEventListener('samara:notif', () => load(page));
  load(1);
})();
