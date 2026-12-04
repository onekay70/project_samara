/* =====================================================================
   PROJECT SAMARA :: Menu Sistem Admin
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);
const state = { page: 1, per_page: 5, q: '', mode: 'create', editId: null, list: [] };

// ---- Elemen ----
const body       = $('body-menu');
const jumlah     = $('jumlah');
const pageInfo   = $('page-info');
const pageBtns   = $('page-btns');
const carian     = $('cari');
const btnTambah  = $('btn-tambah');
const modal      = $('modal-menu');
const modalAlert = $('modal-alert');
const modalTitle = $('modal-title');
const form       = $('form-menu');
const btnSimpan  = $('btn-simpan');
const wrapActive = $('wrap-active');
const selParent  = $('sel-parent');

// ---- Utiliti ----
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

const labelRole = (r) => window.samaraRoles.label(r);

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
//  LIST
// =====================================================================
async function muat() {
  body.innerHTML = `<tr><td colspan="6"><div class="empty">Memuatkan...</div></td></tr>`;

  const p = new URLSearchParams({
    page: state.page, per_page: state.per_page, q: state.q,
  });

  const { ok, data } = await jfetch('/api/admin/menus?' + p);
  if (!ok || !data || !Array.isArray(data.data)) {
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat memuat.</div></td></tr>`;
    return;
  }

  state.list = data.data;
  if (jumlah) jumlah.textContent = data.total;

  // Ambil senarai penuh (untuk parent mapping + dropdown)
  const { data: fullData } = await jfetch('/api/admin/menus?page=1&per_page=50');
  const fullList = fullData?.data || [];
  const titleMap = new Map(fullList.map(m => [m.id, m.title]));

  // ---- Render jadual ----
  if (!state.list.length) {
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Tiada menu.</div></td></tr>`;
  } else {
    body.innerHTML = state.list.map(m => {
      const parentTitle = m.parent_id ? titleMap.get(m.parent_id) : null;
      const rolesStr = (m.role_permissions || []).map(r =>
        `<span class="badge ${window.samaraRoles.badgeClass(r)}"
                style="margin-right:4px;">${esc(labelRole(r))}</span>`
      ).join('');

      return `
        <tr>
          <td><b>${m.sort_order}</b></td>
          <td style="text-align:center;">${
            m.icon
              ? (window.samaraIcons
                  ? window.samaraIcons.html(m.icon, { title: m.title, cls: 'si', wrapClass: '' })
                  : esc(m.icon))
              : '—'
          }</td>
          <td>
            <div class="cell-name">${esc(m.title)}</div>
            <div class="cell-sub">
              <span class="ip-mono">${esc(m.url)}</span>
              ${parentTitle ? ` · ↑ ${esc(parentTitle)}` : ''}
            </div>
          </td>
          <td>${rolesStr}</td>
          <td>${m.is_active
                ? '<span style="color:#16a34a;">●</span> Aktif'
                : '<span style="color:#999;">●</span> Tidak'}</td>
          <td class="cell-actions">
            <button class="icon-btn" data-edit="${esc(m.id)}" title="Kemaskini">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                   stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M12 20h9"/>
                <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
              </svg>
            </button>
            <button class="icon-btn danger" data-del="${esc(m.id)}" title="Padam">
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                   stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <polyline points="3 6 5 6 21 6"/>
                <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
                <line x1="10" y1="11" x2="10" y2="17"/>
                <line x1="14" y1="11" x2="14" y2="17"/>
              </svg>
            </button>
          </td>
        </tr>`;
    }).join('');
  }

  // ---- Isi dropdown parent (top-level sahaja, dari senarai penuh) ----
  const opts = fullList
    .filter(m => !m.parent_id)
    .map(m => `<option value="${m.id}">${esc(m.title)}</option>`)
    .join('');
  selParent.innerHTML = `<option value="">— Tiada (top-level) —</option>${opts}`;

  // ---- Pagination ----
  if (window.samaraPager) {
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
        state.page = 1;
        muat();
      },
    });
  } else {
    console.error('[SAMARA] samaraPager tiada — pastikan pagination.js dimuat sebelum sys_menu.js');
  }
}

// =====================================================================
//  MODAL
// =====================================================================
function bukaModalCreate() {
  state.mode = 'create';
  state.editId = null;
  modalTitle.textContent = 'Menu Baharu';
  form.reset();
  wrapActive.style.display = 'none';
  form.sort_order.value = 10;
  form.querySelectorAll('input[name="roles"]').forEach(c => c.checked = false);
  modalAlert.className = 'alert';
  modal.classList.add('show');
  setTimeout(() => form.title.focus(), 60);
}

function bukaModalEdit(m) {
  state.mode = 'edit';
  state.editId = m.id;
  modalTitle.textContent = 'Kemaskini Menu';
  form.reset();
  form.title.value      = m.title || '';
  form.url.value        = m.url   || '';
  form.icon.value       = m.icon  || '';
  form.sort_order.value = m.sort_order || 0;
  form.parent_id.value  = m.parent_id  || '';
  form.is_active.checked = !!m.is_active;
  wrapActive.style.display = '';

  const roles = m.role_permissions || [];
  form.querySelectorAll('input[name="roles"]').forEach(c => {
    c.checked = roles.includes(c.value);
  });

  modalAlert.className = 'alert';
  modal.classList.add('show');
  setTimeout(() => form.title.focus(), 60);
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

  const roles = Array.from(form.querySelectorAll('input[name="roles"]:checked'))
    .map(c => c.value);
  if (!roles.length) {
    modalAlertBox('Pilih sekurang-kurangnya 1 peranan.', false);
    return;
  }

  btnSimpan.disabled = true;
  const prev = btnSimpan.textContent;
  btnSimpan.textContent = 'Menyimpan...';

  const fd = new FormData(form);
  const payload = {
    title:            (fd.get('title') || '').toString().trim(),
    url:              (fd.get('url')   || '').toString().trim(),
    icon:             (fd.get('icon')  || '').toString().trim() || null,
    parent_id:        (fd.get('parent_id') || '').toString().trim() || null,
    role_permissions: roles,
    sort_order:       parseInt(fd.get('sort_order'), 10) || 0,
  };
  if (state.mode === 'edit') payload.is_active = form.is_active.checked;

  try {
    const url = state.mode === 'create'
      ? '/api/admin/menus'
      : '/api/admin/menus/' + state.editId;
    const method = state.mode === 'create' ? 'POST' : 'PATCH';

    const { ok, data } = await jfetch(url, {
      method,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });

    if (!ok) {
      modalAlertBox(data?.ralat || 'Gagal menyimpan.', false);
      return;
    }

    toast(state.mode === 'create' ? 'Menu dicipta.' : 'Menu dikemaskini.');
    tutupModal();
    muat();
  } catch (e) {
    console.error(e);
    modalAlertBox('Ralat rangkaian.', false);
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
  if (editBtn) {
    let m = state.list.find(x => x.id === editBtn.dataset.edit);
    if (!m) {
      // Fallback: fetch dari server
      const { data } = await jfetch('/api/admin/menus?page=1&per_page=50');
      m = (data?.data || []).find(x => x.id === editBtn.dataset.edit);
    }
    if (m) bukaModalEdit(m);
    return;
  }

  const delBtn = e.target.closest('button[data-del]');
  if (delBtn) {
    if (!confirm('Padam menu ini? Sub-menu juga akan dipadam.')) return;
    const { ok, data } = await jfetch(
      '/api/admin/menus/' + delBtn.dataset.del,
      { method: 'DELETE' }
    );
    if (!ok) return toast(data?.ralat || 'Gagal padam.');
    toast('Menu dipadam.');
    muat();
  }
});

// =====================================================================
//  CARIAN (debounce)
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
//  INIT — peranan dimuat dari DB dahulu (kotak semak dibina secara dinamik)
// =====================================================================
window.samaraRoles.ready.then(() => {
  const box = $('roles-box');
  if (box) window.samaraRoles.renderChecks(box);
  muat();
});
})();