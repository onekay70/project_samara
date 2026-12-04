/* =====================================================================
   PROJECT SAMARA :: Pengguna (CRUD + Icon Actions + Edit Modal)
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);

// ---- State ----
const state = {
  page: 1,
  per_page: 5,       // ← dari 10 → 5
  q: '', role: '',
  currentUser: null,
  mode: 'create',
  editId: null,
};

// ---- Elemen ----
const body       = $('body-pengguna');
const jumlah     = $('jumlah');
const pageBtns   = $('page-btns');
const pageInfo   = $('page-info');   // ← BAHARU
const carian     = $('carian');
const tapisan    = $('tapisan-role');
const modal      = $('modal-pengguna');
const modalAlert = $('modal-alert');
const modalTitle = $('modal-title');
const modalSub   = $('modal-sub');
const form       = $('form-pengguna');
const btnSimpan  = $('btn-simpan');
const btnTambah  = $('btn-tambah');
const btnLogout  = $('logout');
const toastArea  = $('toast-area');
const wrapId     = $('wrap-id');
const wrapStatus = $('wrap-status');
const inputEmel  = $('input-emel');
const hintEmel   = $('hint-emel');
const inputPw    = $('input-pw');
const lblPw      = $('lbl-pw');
const hintPw     = $('hint-pw');

// ---- Utiliti ----
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

const fmtTarikh = (iso) => {
  if (!iso) return '—';
  try {
    return new Date(iso).toLocaleDateString('ms-MY', {
      day: '2-digit', month: 'short', year: 'numeric',
    });
  } catch { return String(iso); }
};

const R = window.samaraRoles;
const badgeClass = (r) => R.badgeClass(r);
const labelRole  = (r) => R.label(r) || '—';
// Label ringkas untuk badge di jadual (jimat ruang)
const shortRole  = (r) => R.short(r);
// Tooltip lengkap (hover untuk tahu maksud singkatan)
const longRole   = (r) => R.label(r);

function toast(mesej) {
  if (!toastArea) return;
  const t = document.createElement('div');
  t.className = 'toast';
  t.textContent = mesej;
  toastArea.appendChild(t);
  setTimeout(() => t.remove(), 4000);
}

function modalAlertBox(m, ok = true) {
  if (!modalAlert) return;
  modalAlert.textContent = m;
  modalAlert.className = 'alert show ' + (ok ? 'alert-ok' : 'alert-error');
  setTimeout(() => { modalAlert.className = 'alert'; }, 5000);
}

// ---- Icon SVG ----
const ICON_EDIT = `
<svg width="16" height="16" viewBox="0 0 24 24" fill="none"
     stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 20h9"/>
  <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
</svg>`;

const ICON_TRASH = `
<svg width="16" height="16" viewBox="0 0 24 24" fill="none"
     stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polyline points="3 6 5 6 21 6"/>
  <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
  <line x1="10" y1="11" x2="10" y2="17"/>
  <line x1="14" y1="11" x2="14" y2="17"/>
</svg>`;

// ---- Fetch helper ----
async function jfetch(url, opts = {}) {
  const r = await fetch(url, { credentials: 'same-origin', ...opts });
  const ct = r.headers.get('content-type') || '';
  let data = null;
  if (ct.includes('application/json')) {
    try { data = await r.json(); } catch { data = null; }
  }
  return { ok: r.ok, status: r.status, data };
}

// =====================================================================
//  SENARAI PENGGUNA
// =====================================================================
async function muat() {
  if (!body) return;
  body.innerHTML = `<tr><td colspan="6"><div class="empty">Memuatkan...</div></td></tr>`;

  const params = new URLSearchParams({
    page:     String(state.page),
    per_page: String(state.per_page),
    q:        state.q || '',
    role:     state.role || '',
  });

  try {
    const { ok, status, data } = await jfetch('/api/admin/pengguna?' + params);
    if (status === 401) { location.href = '/login'; return; }
    if (status === 403) {
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Akses dinafikan.</div></td></tr>`;
      return;
    }
    if (!ok || !data) {
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat memuat data.</div></td></tr>`;
      return;
    }
    render(data);
  } catch (e) {
    console.error('[SAMARA] fetch error:', e);
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat rangkaian.</div></td></tr>`;
  }
}

function render(d) {
  if (!body) return;
  const data       = Array.isArray(d?.data) ? d.data : [];
  const total      = Number(d?.total ?? data.length);
  const page       = Number(d?.page ?? 1);
  const perPage    = Number(d?.per_page ?? state.per_page);
  const totalPages = Number(d?.total_pages ?? Math.max(1, Math.ceil(total / perPage)));

  if (jumlah) jumlah.textContent = total;
  const isSuper = (state.currentUser?.permissions || []).includes('*');

  if (!data.length) {
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Tiada pengguna dijumpai.</div></td></tr>`;
  } else {
    body.innerHTML = data.map(u => {
      const isSelf = state.currentUser && u.id === state.currentUser.id;
      const rolesArr = (u.roles && u.roles.length) ? u.roles : [u.role];
      // Urut ikut tahap: SA > PGW > PL
      const sorted = [...rolesArr].sort((a, b) => R.order(a) - R.order(b));

      const badgeHTML = `
        <div class="role-badges">
          ${sorted.map(r => `
            <span class="badge badge-sm ${badgeClass(r)}"
                  title="${esc(longRole(r))}">
              ${esc(shortRole(r))}
            </span>
          `).join('')}
        </div>
      `;
      const aksi = isSuper
        ? `
          <td class="cell-actions">
            <button class="icon-btn" data-edit="${esc(u.id)}" title="Kemaskini pengguna">
              ${ICON_EDIT}
            </button>
            <button class="icon-btn danger" data-del="${esc(u.id)}"
                    title="${isSelf ? 'Tidak boleh padam akaun sendiri' : 'Padam pengguna'}"
                    ${isSelf ? 'disabled' : ''}>
              ${ICON_TRASH}
            </button>
          </td>`
        : `<td class="cell-actions"><span class="cell-sub">—</span></td>`;

      return `
      <tr>
        <td>
          <div class="cell-name">${esc(u.nama_penuh)}</div>
          ${u.jabatan ? `<div class="cell-sub">${esc(u.jabatan)}</div>` : ''}
        </td>
        <td>
          <div>${esc(u.emel)}</div>
          ${u.no_telefon ? `<div class="cell-sub">${esc(u.no_telefon)}</div>` : ''}
        </td>
        <td>${badgeHTML}</td>
        <td>${esc(u.status || '—')}</td>
        <td>${fmtTarikh(u.created_at)}</td>
        ${aksi}
      </tr>`;
    }).join('');
  }

  samaraPager.render({
    infoEl:  pageInfo,
    btnsEl:  pageBtns,
    page, total, per_page: perPage, total_pages: totalPages,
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
//  MODAL — TAMBAH & EDIT
// =====================================================================
function bukaModalCreate() {
  state.mode   = 'create';
  state.editId = null;

  modalTitle.textContent = 'Tambah Pengguna';
  modalSub.textContent   = 'Cipta akaun baharu untuk pegawai atau pentadbir sistem.';
  modalAlert.className   = 'alert';

  form.reset();
  wrapId.style.display     = 'none';
  wrapStatus.style.display = 'none';
  inputEmel.readOnly       = false;
  hintEmel.style.display   = 'none';
  lblPw.textContent        = 'Kata Laluan Sementara *';
  inputPw.required         = true;
  hintPw.textContent       = 'Minimum 12 aksara + huruf besar, kecil, digit & simbol. Digalakkan tukar selepas login.';
  btnSimpan.textContent    = 'Simpan Pengguna';

  modal.classList.add('show');
  setTimeout(() => form.querySelector('input[name="nama_penuh"]')?.focus(), 60);
}

async function bukaModalEdit(id) {
  state.mode   = 'edit';
  state.editId = id;

  modalTitle.textContent = 'Kemaskini Pengguna';
  modalSub.textContent   = 'Ubah maklumat pengguna. ID dan emel tidak boleh diubah.';
  modalAlert.className   = 'alert';

  // Ambil data terkini dari server
  const { ok, data } = await jfetch('/api/admin/pengguna/' + encodeURIComponent(id));
  if (!ok || !data) {
    toast('Gagal memuat data pengguna.');
    return;
  }

  form.reset();
  form.nama_penuh.value   = data.nama_penuh   || '';
  form.emel.value         = data.emel         || '';
  form.no_telefon.value   = data.no_telefon   || '';
  form.no_kp.value        = data.no_kp        || '';
  form.jabatan.value      = data.jabatan      || '';
  form.role.value         = data.role         || 'PEGAWAI';
  form.status.value       = data.status       || 'AKTIF';
  form.id.value           = data.id;

  wrapId.style.display     = '';
  wrapStatus.style.display = '';
  inputEmel.readOnly       = true;
  hintEmel.style.display   = '';
  lblPw.textContent        = 'Reset Kata Laluan (opsional)';
  inputPw.required         = false;
  inputPw.value            = '';
  hintPw.textContent       = 'Biarkan kosong jika tidak mahu tukar kata laluan.';
  btnSimpan.textContent    = 'Simpan Perubahan';

  // Halang edit peranan sendiri
  if (state.currentUser && data.id === state.currentUser.id) {
    selectRole.disabled = true;
    selectRole.title    = 'Tidak boleh ubah peranan akaun sendiri';
  } else {
    selectRole.disabled = false;
    selectRole.title    = '';
  }

  modal.classList.add('show');
  setTimeout(() => form.nama_penuh.focus(), 60);
}

function tutupModal() {
  modal.classList.remove('show');
  form.reset();
  modalAlert.className = 'alert';
  state.mode   = 'create';
  state.editId = null;
}

// Event modal
btnTambah?.addEventListener('click', bukaModalCreate);
modal?.querySelectorAll('[data-close]').forEach(el =>
  el.addEventListener('click', tutupModal));
modal?.addEventListener('click', (e) => { if (e.target === modal) tutupModal(); });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && modal?.classList.contains('show')) tutupModal();
});

// =====================================================================
//  SIMPAN (CREATE / UPDATE)
// =====================================================================
btnSimpan?.addEventListener('click', async () => {
  if (!form.reportValidity()) return;

  // Kumpul roles
  const roles = getRoles();
  if (roles.length === 0) {
    modalAlertBox('Pilih sekurang-kurangnya 1 peranan.', false);
    return;
  }

  btnSimpan.disabled = true;
  const prev = btnSimpan.textContent;
  btnSimpan.textContent = 'Menyimpan...';

  const fd = new FormData(form);
  const pw = (fd.get('kata_laluan') || '').toString();

  try {
    let r;
    if (state.mode === 'create') {
      const payload = {
        nama_penuh:  (fd.get('nama_penuh')  || '').toString().trim(),
        emel:        (fd.get('emel')        || '').toString().trim(),
        no_telefon:  (fd.get('no_telefon')  || '').toString().trim() || null,
        jabatan:     (fd.get('jabatan')     || '').toString().trim() || null,
        kata_laluan: pw,
        roles:       roles,
      };
      r = await jfetch('/api/admin/pengguna', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
    } else {
      const payload = {
        nama_penuh:  (fd.get('nama_penuh')  || '').toString().trim(),
        no_telefon:  (fd.get('no_telefon')  || '').toString().trim() || null,
        no_kp:       (fd.get('no_kp')       || '').toString().trim() || null,
        jabatan:     (fd.get('jabatan')     || '').toString().trim() || null,
        roles:       roles,
        status:      (fd.get('status')      || 'AKTIF').toString(),
        kata_laluan: pw.trim() || null,
      };
      r = await jfetch('/api/admin/pengguna/' + encodeURIComponent(state.editId), {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
    }

    if (r.status === 401) { location.href = '/login'; return; }
    if (!r.ok) {
      modalAlertBox(r.data?.ralat || `Gagal menyimpan (${r.status}).`, false);
      return;
    }

    modalAlertBox('✅ ' + (r.data?.mesej || 'Berjaya disimpan.'), true);
    toast(state.mode === 'create'
      ? `Pengguna ${r.data?.pengguna?.nama_penuh ?? ''} ditambah.`
      : `Pengguna ${r.data?.pengguna?.nama_penuh ?? ''} dikemaskini.`);

    setTimeout(() => { tutupModal(); muat(); }, 700);
  } catch (e) {
    console.error(e);
    modalAlertBox('Ralat rangkaian.', false);
  } finally {
    btnSimpan.disabled = false;
    btnSimpan.textContent = prev;
  }
});

// =====================================================================
//  AKSI JADUAL — Edit / Delete (delegation)
// =====================================================================
body?.addEventListener('click', async (e) => {
  const editBtn = e.target.closest('button[data-edit]');
  if (editBtn) {
    bukaModalEdit(editBtn.dataset.edit);
    return;
  }

  const delBtn = e.target.closest('button[data-del]');
  if (delBtn) {
    if (delBtn.disabled) return;
    const id = delBtn.dataset.del;
    if (!confirm('Padam pengguna ini? Tindakan tidak boleh diundur.')) return;

    try {
      const { ok, status, data } = await jfetch(
        '/api/admin/pengguna/' + encodeURIComponent(id),
        { method: 'DELETE' }
      );
      if (status === 401) { location.href = '/login'; return; }
      if (status === 403) return toast('Hanya Super Admin boleh padam.');
      if (status === 404) return toast('Pengguna tidak dijumpai.');
      if (!ok)            return toast(data?.ralat || 'Gagal memadam.');

      toast('Pengguna dipadam.');
      muat();
    } catch {
      toast('Ralat rangkaian.');
    }
  }
});

// =====================================================================
//  Helper: Checkbox roles
// =====================================================================
function setRoles(rolesArr) {
  const roles = rolesArr || [];
  form.querySelectorAll('input[name="roles"]').forEach(cb => {
    cb.checked = roles.includes(cb.value);
  });
}

function getRoles() {
  return Array.from(form.querySelectorAll('input[name="roles"]:checked'))
    .map(cb => cb.value);
}

function bukaModalCreate() {
  state.mode = 'create';
  state.editId = null;

  modalTitle.textContent = 'Tambah Pengguna';
  modalSub.textContent   = 'Cipta akaun baharu untuk pegawai atau pentadbir sistem.';
  modalAlert.className   = 'alert';

  form.reset();
  wrapId.style.display     = 'none';
  wrapStatus.style.display = 'none';
  inputEmel.readOnly       = false;
  hintEmel.style.display   = 'none';
  lblPw.textContent        = 'Kata Laluan Sementara *';
  inputPw.required         = true;
  hintPw.textContent       = 'Minimum 12 aksara + huruf besar, kecil, digit & simbol. Digalakkan tukar selepas login.';
  btnSimpan.textContent    = 'Simpan Pengguna';

  // Default: tiada pilihan — admin pilih sendiri
  setRoles([]);

  modal.classList.add('show');
  setTimeout(() => form.nama_penuh.focus(), 60);
}

async function bukaModalEdit(id) {
  state.mode = 'edit';
  state.editId = id;

  modalTitle.textContent = 'Kemaskini Pengguna';
  modalSub.textContent   = 'Ubah maklumat pengguna. ID dan emel tidak boleh diubah.';
  modalAlert.className   = 'alert';

  const { ok, data } = await jfetch('/api/admin/pengguna/' + encodeURIComponent(id));
  if (!ok || !data) { toast('Gagal memuat data pengguna.'); return; }

  form.reset();
  form.nama_penuh.value   = data.nama_penuh   || '';
  form.emel.value         = data.emel         || '';
  form.no_telefon.value   = data.no_telefon   || '';
  form.no_kp.value        = data.no_kp        || '';
  form.jabatan.value      = data.jabatan      || '';
  form.status.value       = data.status       || 'AKTIF';
  form.id.value           = data.id;

  // ⭐ Set roles dari array
  setRoles(data.roles && data.roles.length ? data.roles : [data.role]);

  wrapId.style.display     = '';
  wrapStatus.style.display = '';
  inputEmel.readOnly       = true;
  hintEmel.style.display   = '';
  lblPw.textContent        = 'Reset Kata Laluan (opsional)';
  inputPw.required         = false;
  inputPw.value            = '';
  hintPw.textContent       = 'Biarkan kosong jika tidak mahu tukar kata laluan.';
  btnSimpan.textContent    = 'Simpan Perubahan';

  // Halang SuperAdmin buang role sendiri (client-side hint)
  if (state.currentUser && data.id === state.currentUser.id) {
    // Peranan yang memberi kebenaran '*' (super) dikunci supaya tidak tercabut dari akaun sendiri\n    form.querySelectorAll('input[name="roles"]').forEach(cb => {\n      if (R.isSuper(cb.value)) cb.disabled = true;\n    });
  } else {
    form.querySelectorAll('input[name="roles"]').forEach(cb => cb.disabled = false);
  }

  modal.classList.add('show');
  setTimeout(() => form.nama_penuh.focus(), 60);
}

// =====================================================================
//  PAGINATION & FILTER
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

tapisan?.addEventListener('change', () => {
  state.role = tapisan.value;
  state.page = 1;
  muat();
});

// =====================================================================
//  LOGOUT
// =====================================================================
btnLogout?.addEventListener('click', async (e) => {
  e.preventDefault();
  try { await fetch('/api/auth/logout', { method: 'POST', credentials: 'same-origin' }); } catch {}
  location.href = '/';
});

// =====================================================================
//  INIT
// =====================================================================
(async () => {
  const { ok, data } = await jfetch('/api/auth/me');
  if (!ok) { location.href = '/login'; return; }
  state.currentUser = data;

  // Peranan (dinamik dari DB): kotak semak & tapisan
  await R.ready;
  const box = $('roles-box');
  if (box) R.renderChecks(box, { withIcon: true });
  if (tapisan) R.fillSelect(tapisan);

  // Sembunyikan butang tambah jika bukan Super Admin
  if (!(data.permissions || []).includes('*') && btnTambah) {
    btnTambah.style.display = 'none';
  }
  muat();
})();

})();