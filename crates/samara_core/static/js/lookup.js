/* =====================================================================
   PROJECT SAMARA :: Lookup Admin (5 hierarki + Pagination)
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);
const seg = location.pathname.split('/').filter(Boolean);
const jenis = ['negeri','bandar','daerah','mukim','poskod'].includes(seg[2]) ? seg[2] : 'negeri';

const CONFIG = {
  negeri: {
    title: 'Negeri',
    parentLabel: null,
    parentApi:   null,
    listApi: '/api/admin/lookup/negeri',
    crudApi: '/api/admin/lookup/negeri',
    columns: ['Kod','Nama','Status','Tindakan'],
    showKod: true, showNama: true, showPoskod: false,
    parentField: false,
  },
  bandar: {
    title: 'Bandar',
    parentLabel: 'Negeri',
    parentApi:   '/api/admin/lookup/negeri',
    listApi: '/api/admin/lookup/bandar',
    crudApi: '/api/admin/lookup/bandar',
    columns: ['Kod','Negeri','Nama','Status','Tindakan'],
    showKod: false, showNama: true, showPoskod: false,
    parentField: true,
  },
  daerah: {
    title: 'Daerah',
    parentLabel: 'Bandar',
    parentApi:   '/api/admin/lookup/bandar',
    listApi: '/api/admin/lookup/daerah',
    crudApi: '/api/admin/lookup/daerah',
    columns: ['Kod','Bandar','Nama','Status','Tindakan'],
    showKod: false, showNama: true, showPoskod: false,
    parentField: true,
  },
  mukim: {
    title: 'Mukim',
    parentLabel: 'Daerah',
    parentApi:   '/api/admin/lookup/daerah',
    listApi: '/api/admin/lookup/mukim',
    crudApi: '/api/admin/lookup/mukim',
    columns: ['Kod','Daerah','Nama','Status','Tindakan'],
    showKod: false, showNama: true, showPoskod: false,
    parentField: true,
  },
  poskod: {
    title: 'Poskod',
    parentLabel: 'Bandar',
    parentApi:   '/api/admin/lookup/bandar',
    // Bandar terlalu banyak untuk satu dropdown → tapis dahulu mengikut Negeri
    grandLabel:  'Negeri',
    grandApi:    '/api/admin/lookup/negeri',
    listApi: '/api/admin/lookup/poskod',
    crudApi: '/api/admin/lookup/poskod',
    columns: ['Kod','Bandar','Poskod','Status','Tindakan'],
    showKod: false, showNama: false, showPoskod: true,
    parentField: true,
  },
};

const cfg = CONFIG[jenis];

// ---- Elemen ----
const thead       = $('lookup-thead');
const body        = $('body-lookup');
const pageInfo    = $('lookup-page-info');
const pageBtns    = $('lookup-page-btns');
const btnTambah   = $('btn-tambah');
const modal       = $('modal-lookup');
const modalAlert  = $('modal-alert');
const modalTitle  = $('modal-title');
const modalSub    = $('modal-sub');
const form        = $('form-lookup');
const btnSimpan   = $('btn-simpan');
const fieldParent = $('field-parent');
const fieldGrand  = $('field-grand');
const labelGrand  = $('label-grand');
const selGrand    = $('sel-grand');
const fieldKod    = $('field-kod');
const fieldNama   = $('field-nama');
const fieldPoskod = $('field-poskod');
const fieldActive = $('field-active');
const labelParent = $('label-parent');
const selParent   = $('sel-parent');
const lookupTitle = $('lookup-title');
const lookupSub   = $('lookup-sub');
const carian      = $('cari');
const jumlah      = $('jumlah');

// ---- State ----
const state = { page: 1, per_page: 5, q: '', mode: 'create', editKey: null, list: [] };

// ---- Helper ----
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

async function jfetch(url, opts = {}) {
  const r = await fetch(url, { credentials: 'same-origin', ...opts });
  const ct = r.headers.get('content-type') || '';
  const data = ct.includes('json') ? await r.json().catch(() => null) : null;
  return { ok: r.ok, status: r.status, data };
}

function toast(m) {
  const t = document.createElement('div');
  t.className = 'toast'; t.textContent = m;
  $('toast-area')?.appendChild(t);
  setTimeout(() => t.remove(), 4000);
}

function modalAlertBox(m, ok = true) {
  modalAlert.textContent = m;
  modalAlert.className = 'alert show ' + (ok ? 'alert-ok' : 'alert-error');
  setTimeout(() => { modalAlert.className = 'alert'; }, 5000);
}

// =====================================================================
//  Carian (debounce)
// =====================================================================
let timerCari;
carian?.addEventListener('input', () => {
  clearTimeout(timerCari);
  timerCari = setTimeout(() => {
    state.q = carian.value.trim();
    state.page = 1;
    muat();
  }, 350);
});

// =====================================================================
//  Init UI ikut jenis
// =====================================================================
function initUI() {
  lookupTitle.textContent = cfg.title;
  lookupSub.textContent   = `Urus senarai ${cfg.title.toLowerCase()}.`;

  document.querySelectorAll('#lookup-tabs .tab').forEach(el => {
    const isCurrent = el.dataset.jenis === jenis;
    el.classList.toggle('active', isCurrent);
    if (isCurrent) { el.setAttribute('aria-current', 'page'); } else { el.removeAttribute('aria-current'); }
  });

  thead.innerHTML = `<tr>${
    cfg.columns.map((c, i) =>
      `<th${i === cfg.columns.length - 1
          ? ' style="width:90px; text-align:right;"' : ''}>${c.toUpperCase()}</th>`
    ).join('')
  }</tr>`;

  fieldKod.style.display    = cfg.showKod    ? '' : 'none';
  fieldNama.style.display   = cfg.showNama   ? '' : 'none';
  fieldPoskod.style.display = cfg.showPoskod ? '' : 'none';
  fieldParent.style.display = cfg.parentField ? '' : 'none';
  fieldGrand.style.display  = 'none';   // dipaparkan hanya semasa "Tambah"
  if (cfg.parentField) labelParent.textContent = cfg.parentLabel + ' *';

  form.kod.required    = cfg.showKod;
  form.nama.required   = cfg.showNama;
  form.poskod.required = cfg.showPoskod;
  form.parent.required = cfg.parentField;
}

// =====================================================================
//  Load parents (dropdown)
// =====================================================================
function fillParentSelect(items) {
  selParent.innerHTML = `<option value="">— Pilih ${esc(cfg.parentLabel)} —</option>` +
    items.map(p => `<option value="${esc(p.kod)}">${esc(p.nama || p.poskod || p.kod)} (${esc(p.kod)})</option>`).join('');
}

// Ambil SEMUA halaman (had server 50 sehalaman; cth. Perak ada 77 bandar).
async function fetchList(api, parent) {
  const out = [];
  for (let page = 1; page <= 50; page++) {
    const q = new URLSearchParams({ page, per_page: 50 });
    if (parent) q.set('parent', parent);
    const r = await jfetch(api + '?' + q);
    const d = r.ok ? r.data : null;
    if (!d) break;
    if (Array.isArray(d)) return d;
    out.push(...(d.data || []));
    if (page >= (d.total_pages || 1)) break;
  }
  return out;
}

async function loadParents() {
  if (!cfg.parentField) return;

  if (cfg.grandApi) {
    // Dua langkah: pilih induk-atas (cth. Negeri) → senarai induk (cth. Bandar) ditapis
    labelGrand.textContent = cfg.grandLabel;
    const grands = await fetchList(cfg.grandApi);
    selGrand.innerHTML = `<option value="">— Pilih ${esc(cfg.grandLabel)} —</option>` +
      grands.map(g => `<option value="${esc(g.kod)}">${esc(g.nama)} (${esc(g.kod)})</option>`).join('');
    fillParentSelect([]);
    return;
  }

  fillParentSelect(await fetchList(cfg.parentApi));
}

selGrand?.addEventListener('change', async () => {
  fillParentSelect(selGrand.value ? await fetchList(cfg.parentApi, selGrand.value) : []);
});

// =====================================================================
//  List (paginated)
// =====================================================================
async function muat() {
  body.innerHTML = `<tr><td colspan="${cfg.columns.length}"><div class="empty">Memuatkan...</div></td></tr>`;

  const p = new URLSearchParams({
    page: state.page, per_page: state.per_page, q: state.q,
  });

  const { ok, data } = await jfetch(cfg.listApi + '?' + p);
  if (!ok || !data || !Array.isArray(data.data)) {
    body.innerHTML = `<tr><td colspan="${cfg.columns.length}"><div class="empty">Ralat memuat.</div></td></tr>`;
    return;
  }

  state.list = data.data;

  // ⭐ Update jumlah
  if (jumlah) jumlah.textContent = data.total;

  if (!data.data.length) {
    body.innerHTML = `<tr><td colspan="${cfg.columns.length}"><div class="empty">Tiada rekod.</div></td></tr>`;
  } else {
    body.innerHTML = data.data.map(row => {
      const cells = [];
      cells.push(`<td><span class="ip-mono">${esc(row.kod)}</span></td>`);
      if (jenis === 'bandar') cells.push(`<td>${esc(row.negeri_kod)}</td>`);
      if (jenis === 'daerah') cells.push(`<td>${esc(row.bandar_kod)}</td>`);
      if (jenis === 'mukim')  cells.push(`<td>${esc(row.daerah_kod)}</td>`);
      if (jenis === 'poskod') cells.push(`<td>${esc(row.bandar_kod)}</td>`);
      if (cfg.showNama)   cells.push(`<td>${esc(row.nama)}</td>`);
      if (cfg.showPoskod) cells.push(`<td><b>${esc(row.poskod)}</b></td>`);
      cells.push(`<td>${row.is_active
        ? '<span style="color:#16a34a;">●</span> Aktif'
        : '<span style="color:#999;">●</span> Tidak'}</td>`);
      cells.push(`
        <td class="cell-actions">
          <button class="icon-btn" data-edit="${esc(row.kod)}" title="Kemaskini">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                 stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 20h9"/>
              <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
            </svg>
          </button>
          <button class="icon-btn danger" data-del="${esc(row.kod)}" title="Padam">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                 stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="3 6 5 6 21 6"/>
              <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
              <line x1="10" y1="11" x2="10" y2="17"/>
              <line x1="14" y1="11" x2="14" y2="17"/>
            </svg>
          </button>
        </td>
      `);
      return `<tr>${cells.join('')}</tr>`;
    }).join('');
  }

  samaraPager.render({
    infoEl: pageInfo,
    btnsEl: pageBtns,
    page:        data.page,
    total:       data.total,
    per_page:    data.per_page,
    total_pages: data.total_pages,
    onPage: (p) => {
      state.page = p;
      muat();
      window.scrollTo({ top: 0, behavior: 'smooth' });
    },
    onPerPage: (n) => {
      state.per_page = n;
      state.page     = 1;
      muat();
    },
  });
}

// =====================================================================
//  Modal
// =====================================================================
async function bukaModalCreate() {
  state.mode = 'create';
  state.editKey = null;
  modalTitle.textContent = `Tambah ${cfg.title}`;
  modalSub.textContent   = `Isi maklumat ${cfg.title.toLowerCase()} baharu.`;
  form.reset();
  fieldActive.style.display = 'none';
  modalAlert.className = 'alert';
  fieldGrand.style.display = cfg.grandApi ? '' : 'none';
  await loadParents();
  modal.classList.add('show');
  setTimeout(() => form.querySelector('input:not([readonly]):not([type=checkbox]):not([type=hidden])')?.focus(), 60);
}

async function bukaModalEdit(kod) {
  const row = state.list.find(r => r.kod === kod);
  if (!row) return;

  state.mode = 'edit';
  state.editKey = kod;
  modalTitle.textContent = `Kemaskini ${cfg.title}`;
  modalSub.textContent   = `Ubah maklumat ${cfg.title.toLowerCase()}.`;
  form.reset();
  modalAlert.className = 'alert';
  fieldGrand.style.display = 'none';
  if (cfg.grandApi) {
    // Induk tidak boleh diubah semasa kemaskini → cukup satu pilihan sahaja
    const pk = row.bandar_kod || row.negeri_kod || row.daerah_kod || row.mukim_kod || '';
    selParent.innerHTML = `<option value="${esc(pk)}">${esc(pk)}</option>`;
  } else {
    await loadParents();
  }

  if (cfg.showKod)    { form.kod.value    = row.kod; form.kod.readOnly = true; }
  if (cfg.showNama)   form.nama.value     = row.nama    || '';
  if (cfg.showPoskod) form.poskod.value   = row.poskod  || '';
  if (cfg.parentField) {
    form.parent.value    = row.negeri_kod || row.bandar_kod || row.daerah_kod || row.mukim_kod || '';
    form.parent.disabled = true;
  }
  form.is_active.checked = !!row.is_active;
  fieldActive.style.display = '';

  modal.classList.add('show');
}

function tutupModal() {
  modal.classList.remove('show');
  form.reset();
  form.kod.readOnly    = false;
  form.parent.disabled = false;
  modalAlert.className = 'alert';
}

btnTambah?.addEventListener('click', bukaModalCreate);
modal?.querySelectorAll('[data-close]').forEach(el => el.addEventListener('click', tutupModal));
modal?.addEventListener('click', (e) => { if (e.target === modal) tutupModal(); });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && modal.classList.contains('show')) tutupModal();
});

// =====================================================================
//  Save
// =====================================================================
btnSimpan?.addEventListener('click', async () => {
  if (!form.reportValidity()) return;
  btnSimpan.disabled = true;
  const prev = btnSimpan.textContent;
  btnSimpan.textContent = 'Menyimpan...';

  const fd = new FormData(form);
  const payload = {};
  if (cfg.showKod)    payload.kod    = (fd.get('kod')    || '').toString().trim();
  if (cfg.showNama)   payload.nama   = (fd.get('nama')   || '').toString().trim();
  if (cfg.showPoskod) payload.poskod = (fd.get('poskod') || '').toString().trim();
  if (cfg.parentField && state.mode === 'create') {
    payload.parent = (fd.get('parent') || '').toString().trim();
  }
  if (state.mode === 'edit') payload.is_active = form.is_active.checked;

  try {
    const url = state.mode === 'create'
      ? cfg.crudApi
      : `${cfg.crudApi}/${encodeURIComponent(state.editKey)}`;
    const method = state.mode === 'create' ? 'POST' : 'PATCH';

    const { ok, data } = await jfetch(url, {
      method, headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    if (!ok) { modalAlertBox(data?.ralat || 'Gagal menyimpan.', false); return; }

    toast(state.mode === 'create' ? `${cfg.title} ditambah.` : `${cfg.title} dikemaskini.`);
    tutupModal();
    muat();
  } catch {
    modalAlertBox('Ralat rangkaian.', false);
  } finally {
    btnSimpan.disabled = false;
    btnSimpan.textContent = prev;
  }
});

// =====================================================================
//  Actions
// =====================================================================
body?.addEventListener('click', async (e) => {
  const editBtn = e.target.closest('button[data-edit]');
  if (editBtn) { bukaModalEdit(editBtn.dataset.edit); return; }

  const delBtn = e.target.closest('button[data-del]');
  if (delBtn) {
    const kod = delBtn.dataset.del;
    if (!confirm(`Padam "${kod}"? Tindakan tidak boleh diundur.`)) return;
    const { ok, data } = await jfetch(`${cfg.crudApi}/${encodeURIComponent(kod)}`, { method: 'DELETE' });
    if (!ok) { toast(data?.ralat || 'Gagal padam.'); return; }
    toast(`${cfg.title} dipadam.`);
    muat();
  }
});

// =====================================================================
//  Init
// =====================================================================
initUI();
muat();
})();