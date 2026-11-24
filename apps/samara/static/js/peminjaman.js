/* =====================================================================
   SAMARA :: Peminjaman — tempahan / kelulusan / serah / pulang
   Awam: hantar + batal TEMPAHAN sendiri; Pegawai: aliran penuh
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
  let bolehUrus = false;
  let bolehHantar = false;
  let sayaId = null;
  let sayaNama = '';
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

  function syncAwamUi() {
    const peg = $('page-desc-pegawai');
    const awam = $('page-desc-awam');
    if (peg) peg.hidden = !bolehUrus;
    if (awam) awam.hidden = !!bolehUrus;
    if ($('btn-export')) $('btn-export').hidden = !bolehUrus;
    if ($('btn-tambah')) $('btn-tambah').hidden = !bolehHantar;
  }

  async function loadMe() {
    try {
      const r = await fetch('/api/auth/me', { credentials: 'same-origin' });
      if (!r.ok) return;
      const u = await r.json();
      sayaNama = u.nama_penuh || '';
    } catch (_) { /* ignore */ }
  }

  async function loadTindakan(id) {
    const box = $('tindakan-box');
    const list = $('tindakan-list');
    if (!box || !list || !id) { if (box) box.hidden = true; return; }
    const r = await fetch('/api/peminjaman/' + id + '/tindakan', { credentials: 'same-origin' });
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

  function actionButtons(row) {
    const id = esc(row.id);
    const st = row.status;
    if (bolehUrus) {
      const bits = [`<button type="button" class="btn btn-sm btn-secondary" data-edit="${id}">Edit</button>`];
      if (st === 'TEMPAHAN') {
        bits.push(`<button type="button" class="btn btn-sm btn-primary" data-act="${id}" data-status="DILULUSKAN">Lulus</button>`);
        bits.push(`<button type="button" class="btn btn-sm btn-danger" data-act="${id}" data-status="DITOLAK">Tolak</button>`);
      } else if (st === 'DILULUSKAN') {
        bits.push(`<button type="button" class="btn btn-sm btn-primary" data-act="${id}" data-status="DIPINJAM">Serah</button>`);
        bits.push(`<button type="button" class="btn btn-sm btn-danger" data-act="${id}" data-status="DIBATALKAN">Batal</button>`);
      } else if (st === 'DIPINJAM') {
        bits.push(`<button type="button" class="btn btn-sm btn-primary" data-act="${id}" data-status="DIPULANGKAN">Pulang</button>`);
        bits.push(`<button type="button" class="btn btn-sm btn-danger" data-act="${id}" data-status="DIBATALKAN">Batal</button>`);
      } else {
        bits.push(`<button type="button" class="btn btn-sm btn-danger" data-del="${id}">Padam</button>`);
      }
      return bits.join(' ');
    }
    const bits = [`<button type="button" class="btn btn-sm btn-secondary" data-edit="${id}">Lihat</button>`];
    if (st === 'TEMPAHAN' && row.created_by === sayaId && bolehHantar) {
      bits.push(`<button type="button" class="btn btn-sm btn-danger" data-act="${id}" data-status="DIBATALKAN">Batal</button>`);
    }
    return bits.join(' ');
  }

  async function openModal(row) {
    if (!row && !bolehHantar) { toast('Tiada kebenaran menghantar tempahan.', false); return; }
    editId = row?.id || null;
    $('modal-title').textContent = editId
      ? (bolehUrus ? 'Kemaskini / Jejak' : 'Status Tempahan')
      : 'Tempahan Baharu';
    $('modal-sub').textContent = editId
      ? (bolehUrus ? 'Kemaskini maklumat atau lihat jejak tindakan.' : 'Status tempahan anda.')
      : (bolehUrus ? 'Buat tempahan (atau tandakan pinjam segera).' : 'Pilih aset dan hantar tempahan.');
    alertEl.className = 'alert';
    alertEl.textContent = '';
    form.reset();

    const createOnly = !editId;
    $('field-aset').hidden = !createOnly;
    $('field-aset-label').hidden = createOnly;
    $('field-segera').hidden = !createOnly || !bolehUrus;
    form.aset_id.required = createOnly;
    form.tarikh_pinjam.disabled = !!editId;

    const awamEdit = !bolehUrus && editId && row.status === 'TEMPAHAN' && row.created_by === sayaId;
    const canSave = createOnly
      ? bolehHantar
      : (bolehUrus && ['TEMPAHAN', 'DILULUSKAN', 'DIPINJAM'].includes(row.status)) || awamEdit;
    $('btn-simpan').hidden = !canSave;

    if (editId) {
      $('aset-label').value = `${row.aset_kod} — ${row.aset_nama}`;
      form.peminjam.value = row.peminjam || '';
      form.jabatan.value = row.jabatan || '';
      form.tarikh_pinjam.value = fmtDate(row.tarikh_pinjam);
      form.tarikh_jangka_pulang.value = row.tarikh_jangka_pulang
        ? fmtDate(row.tarikh_jangka_pulang) : '';
      form.catatan.value = row.catatan || '';
      const locked = !['TEMPAHAN', 'DILULUSKAN', 'DIPINJAM'].includes(row.status);
      const editable = bolehUrus ? !locked : awamEdit;
      form.peminjam.disabled = !editable || !bolehUrus;
      form.jabatan.disabled = !editable;
      form.tarikh_jangka_pulang.disabled = !editable;
      form.catatan.disabled = !editable;
      await loadTindakan(row.id);
    } else {
      form.peminjam.value = bolehUrus ? '' : sayaNama;
      form.peminjam.disabled = !bolehUrus;
      form.jabatan.disabled = false;
      form.tarikh_jangka_pulang.disabled = false;
      form.catatan.disabled = false;
      $('tindakan-box').hidden = true;
      await loadAsetOptions();
      form.tarikh_pinjam.value = new Date().toISOString().slice(0, 10);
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
    bolehUrus = !!d.boleh_urus;
    bolehHantar = !!d.boleh_hantar;
    sayaId = d.saya_id || null;
    syncAwamUi();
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
        <td><code>${esc(row.aset_kod)}</code><div class="meta">${esc(row.aset_nama)}</div></td>
        <td>${esc(row.peminjam)}</td>
        <td>${esc(row.jabatan || '—')}</td>
        <td>${esc(fmtDate(row.tarikh_pinjam))}</td>
        <td>${esc(fmtDate(row.tarikh_jangka_pulang))}</td>
        <td><span class="badge">${esc(row.status)}</span></td>
        <td style="text-align:right">${actionButtons(row)}</td>`;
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
      peminjam: form.peminjam.value.trim() || sayaNama,
      jabatan: form.jabatan.value.trim() || null,
      tarikh_pinjam: form.tarikh_pinjam.value || null,
      tarikh_jangka_pulang: form.tarikh_jangka_pulang.value || null,
      catatan: form.catatan.value.trim() || null,
      segera: bolehUrus && !!$('chk-segera')?.checked,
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
    toast(editId ? 'Peminjaman dikemaskini.' : (payloadCreate.segera ? 'Pinjaman segera direkod.' : 'Tempahan dihantar.'), true);
    load(editId ? page : 1);
  });

  const CONFIRM = {
    DILULUSKAN: 'Luluskan tempahan ini?',
    DITOLAK: 'Tolak tempahan ini?',
    DIPINJAM: 'Serahkan aset kepada peminjam? Status aset akan jadi DIPINJAM.',
    DIPULANGKAN: 'Tandakan aset sebagai dipulangkan?',
    DIBATALKAN: 'Batalkan rekod ini?',
  };

  async function patchStatus(id, status) {
    const msg = CONFIRM[status] || `Tukar status ke ${status}?`;
    if (!confirm(msg)) return;
    const r = await fetch('/api/peminjaman/' + id, {
      method: 'PATCH', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ status }),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) { toast(d.ralat || 'Gagal mengemas kini.', false); return; }
    toast(`Status → ${status}`, true);
    load(page);
  }

  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    if (edit) {
      openModal(cache.get(edit.getAttribute('data-edit')) || null);
      return;
    }
    const act = e.target.closest('[data-act]');
    if (act) {
      await patchStatus(act.getAttribute('data-act'), act.getAttribute('data-status'));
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
  window.addEventListener('samara:notif', () => load(page));

  loadMe().then(() => load(1));
})();
