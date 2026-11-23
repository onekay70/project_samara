/* =====================================================================
   PROJECT SAMARA :: Announcement Admin CRUD
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);
const state = { page: 1, per_page: 5, q: '', kind: '', mode: 'create', editId: null };

const body       = $('body-ann');
const pageInfo   = $('page-info');
const pageBtns   = $('page-btns');
const carian     = $('cari');
const tapisan    = $('tapisan-jenis');
const modal      = $('modal-ann');
const modalAlert = $('modal-alert');
const modalTitle = $('modal-title');
const form       = $('form-ann');
const btnSimpan  = $('btn-simpan');
const btnTambah  = $('btn-tambah');
const wrapStatus = $('wrap-status');

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

const fmtDate = (iso) => {
  if (!iso) return '—';
  try {
    const d = new Date(iso);
    const tarikh = d.toLocaleDateString('en-GB', {
      day: '2-digit', month: 'short', year: 'numeric',
    });
    const masa = d.toLocaleTimeString('en-US', {
      hour: '2-digit', minute: '2-digit', hour12: true,
    });
    return `<div>${tarikh}</div><div style="font-size:11px;color:var(--text-3);">${masa}</div>`;
  } catch { return iso; }
};

const badgeFor = (k) => ({
  INFO:    '<span class="tag tag-login">INFO</span>',
  WARNING: '<span class="tag tag-login_failed">WARNING</span>',
  PROMO:   '<span class="tag tag-create">PROMO</span>',
}[k] || k);

async function jfetch(url, opts = {}) {
  const r = await fetch(url, { credentials: 'same-origin', ...opts });
  const ct = r.headers.get('content-type') || '';
  const data = ct.includes('json') ? await r.json().catch(() => null) : null;
  return { ok: r.ok, status: r.status, data };
}

function toast(m) {
  const t = document.createElement('div');
  t.className = 'toast';
  t.textContent = m;
  document.getElementById('toast-area')?.appendChild(t);
  setTimeout(() => t.remove(), 4000);
}

// =====================================================================
//  LIST
// =====================================================================
async function muat() {
  body.innerHTML = `<tr><td colspan="6"><div class="empty">Memuatkan...</div></td></tr>`;

  const p = new URLSearchParams({
    page: state.page,
    per_page: state.per_page,
    q: state.q,
    kind: state.kind,
  });

  const { ok, status, data } = await jfetch('/api/admin/announcements?' + p);

  if (status === 401) { location.href = '/login'; return; }
  if (!ok || !data) {
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat memuat.</div></td></tr>`;
    return;
  }

  // ⭐ RENDER ROWS (bahagian yang hilang!)
  const rows = data.data || [];
  if (!rows.length) {
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Tiada pengumuman.</div></td></tr>`;
  } else {
    body.innerHTML = rows.map(a => `
      <tr>
        <td><div class="cell-name">${esc(a.title)}</div></td>
        <td>
          <div style="max-width:360px; overflow:hidden; text-overflow:ellipsis;
                      white-space:nowrap; color:var(--text-2);">
            ${esc(a.content)}
          </div>
        </td>
        <td>${badgeFor(a.kind || a.type)}</td>
        <td>${a.is_active
              ? '<span style="color:#16a34a;">●</span> Aktif'
              : '<span style="color:#999;">●</span> Tidak'}</td>
        <td>${fmtDate(a.created_at)}</td>
        <td class="cell-actions">
          <button class="icon-btn" data-edit="${esc(a.id)}" title="Kemaskini">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                 stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 20h9"/>
              <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
            </svg>
          </button>
          <button class="icon-btn danger" data-del="${esc(a.id)}" title="Padam">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                 stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="3 6 5 6 21 6"/>
              <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
              <line x1="10" y1="11" x2="10" y2="17"/>
              <line x1="14" y1="11" x2="14" y2="17"/>
            </svg>
          </button>
        </td>
      </tr>
    `).join('');
  }

  // ⭐ RENDER PAGINATION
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
//  MODAL
// =====================================================================
function bukaModalCreate() {
  state.mode = 'create';
  state.editId = null;
  modalTitle.textContent = 'Pengumuman Baharu';
  modalAlert.className = 'alert';
  form.reset();
  wrapStatus.style.display = 'none';
  modal.classList.add('show');
  setTimeout(() => form.title?.focus(), 60);
}

async function bukaModalEdit(id) {
  state.mode = 'edit';
  state.editId = id;
  modalTitle.textContent = 'Kemaskini Pengumuman';
  form.reset();
  modalAlert.className = 'alert';
  wrapStatus.style.display = '';

  // Ambil data dari server (fallback ke cache jika tiada endpoint GET single)
  const { ok, data } = await jfetch('/api/admin/announcements/' + id);
  if (ok && data) {
    form.title.value    = data.title    || '';
    form.content.value  = data.content  || '';
    form.kind.value     = data.kind || data.type || 'INFO';
    form.is_active.checked = !!data.is_active;
    if (data.ends_at) {
      // ISO → datetime-local format (YYYY-MM-DDTHH:MM)
      const d = new Date(data.ends_at);
      const pad = (n) => String(n).padStart(2, '0');
      form.ends_at.value = `${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
    }
  } else {
    // Fallback: cari dalam senarai tempatan
    const list = await ambilSenaraiTempatan();
    const a = list.find(x => x.id === id);
    if (a) {
      form.title.value    = a.title   || '';
      form.content.value  = a.content || '';
      form.kind.value     = a.kind || a.type || 'INFO';
      form.is_active.checked = !!a.is_active;
    }
  }

  modal.classList.add('show');
  setTimeout(() => form.title?.focus(), 60);
}

async function ambilSenaraiTempatan() {
  const { ok, data } = await jfetch('/api/admin/announcements?page=1&per_page=50');
  return ok && data ? (data.data || []) : [];
}

function tutupModal() {
  modal.classList.remove('show');
  form.reset();
  modalAlert.className = 'alert';
}

btnTambah?.addEventListener('click', bukaModalCreate);
modal?.querySelectorAll('[data-close]').forEach(el => el.addEventListener('click', tutupModal));
modal?.addEventListener('click', (e) => { if (e.target === modal) tutupModal(); });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && modal.classList.contains('show')) tutupModal();
});

// =====================================================================
//  SAVE
// =====================================================================
btnSimpan?.addEventListener('click', async () => {
  if (!form.reportValidity()) return;
  btnSimpan.disabled = true;
  const prev = btnSimpan.textContent;
  btnSimpan.textContent = 'Menyimpan...';

  const fd = new FormData(form);
  const rawEnds = (fd.get('ends_at') || '').toString().trim();

  let ends_at = null;
  if (rawEnds) {
    const d = new Date(rawEnds);
    if (!isNaN(d.getTime())) ends_at = d.toISOString();
  }

  const payload = {
    title:    (fd.get('title')   || '').toString().trim(),
    content:  (fd.get('content') || '').toString().trim(),
    kind:     (fd.get('kind')    || 'INFO').toString(),
    ends_at:  ends_at,
  };

  try {
    let r;
    if (state.mode === 'create') {
      r = await jfetch('/api/admin/announcements', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
    } else {
      payload.is_active = (fd.get('is_active') === 'true' || form.is_active?.checked === true);
      r = await jfetch('/api/admin/announcements/' + state.editId, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
    }

    if (!r.ok) {
      modalAlert.textContent = r.data?.ralat || 'Gagal menyimpan.';
      modalAlert.className = 'alert show alert-error';
      return;
    }
    toast(state.mode === 'create' ? 'Pengumuman dicipta.' : 'Pengumuman dikemaskini.');
    tutupModal();
    muat();
  } catch {
    modalAlert.textContent = 'Ralat rangkaian.';
    modalAlert.className = 'alert show alert-error';
  } finally {
    btnSimpan.disabled = false;
    btnSimpan.textContent = prev;
  }
});

// =====================================================================
//  ACTIONS
// =====================================================================
body?.addEventListener('click', async (e) => {
  const editBtn = e.target.closest('button[data-edit]');
  if (editBtn) { bukaModalEdit(editBtn.dataset.edit); return; }

  const delBtn = e.target.closest('button[data-del]');
  if (delBtn) {
    if (!confirm('Padam pengumuman ini?')) return;
    const { ok, status, data } = await jfetch(
      '/api/admin/announcements/' + delBtn.dataset.del,
      { method: 'DELETE' }
    );
    if (status === 401) { location.href = '/login'; return; }
    if (status === 403) return toast('Hanya Super Admin boleh padam.');
    if (!ok) return toast(data?.ralat || 'Gagal padam.');
    toast('Pengumuman dipadam.');
    muat();
  }
});

// =====================================================================
//  FILTERS
// =====================================================================
let t1;
carian?.addEventListener('input', () => {
  clearTimeout(t1);
  t1 = setTimeout(() => {
    state.q = carian.value.trim();
    state.page = 1;
    muat();
  }, 350);
});

tapisan?.addEventListener('change', () => {
  state.kind = tapisan.value;
  state.page = 1;
  muat();
});

// =====================================================================
//  INIT
// =====================================================================
muat();
})();