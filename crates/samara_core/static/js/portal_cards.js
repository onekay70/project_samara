/* =====================================================================
   PROJECT SAMARA :: Portal Cards Admin
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);
const state = { page: 1, per_page: 5, q: '', mode: 'create', editId: null };

// ---- Elemen ----
const body       = $('body-cards');
const jumlah     = $('jumlah');
const pageInfo   = $('page-info');
const pageBtns   = $('page-btns');
const carian     = $('cari');
const btnTambah  = $('btn-tambah');
const modal      = $('modal-card');
const form       = $('form-card');
const btnSimpan  = $('btn-simpan');
const modalAlert = $('mc-alert');
const wrapActive = $('wrap-active');
const modalTitle = $('mc-title');

// ---- Utiliti ----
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
//  LIST
// =====================================================================
async function muat() {
  body.innerHTML = `<tr><td colspan="5"><div class="empty">Memuatkan...</div></td></tr>`;

  const p = new URLSearchParams({
    page: state.page, per_page: state.per_page, q: state.q,
  });

  const { ok, data } = await jfetch('/api/admin/portal-cards?' + p);
  if (!ok || !data || !Array.isArray(data.data)) {
    body.innerHTML = `<tr><td colspan="5"><div class="empty">Ralat memuat.</div></td></tr>`;
    return;
  }

  if (jumlah) jumlah.textContent = data.total;

  if (!data.data.length) {
    body.innerHTML = `<tr><td colspan="5"><div class="empty">Tiada kad.</div></td></tr>`;
  } else {
    body.innerHTML = data.data.map(c => `
      <tr>
        <td><b>${c.layout_order}</b></td>
        <td>${
          c.icon
            ? (window.samaraIcons
                ? window.samaraIcons.html(c.icon, { title: c.title, cls: 'si', wrapClass: '' })
                : esc(c.icon))
            : '—'
        }</td>
        <td>
          <div class="cell-name">${esc(c.title)}</div>
          <div class="cell-sub" style="max-width:420px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;">
            ${esc(c.description)}
          </div>
        </td>
        <td>${c.is_active
              ? '<span style="color:#16a34a;">●</span> Aktif'
              : '<span style="color:#999;">●</span> Tidak'}</td>
        <td class="cell-actions">
          <button class="icon-btn" data-edit="${esc(c.id)}" title="Kemaskini">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                 stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 20h9"/>
              <path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/>
            </svg>
          </button>
          <button class="icon-btn danger" data-del="${esc(c.id)}" title="Padam">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                 stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="3 6 5 6 21 6"/>
              <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/>
              <line x1="10" y1="11" x2="10" y2="17"/>
              <line x1="14" y1="11" x2="14" y2="17"/>
            </svg>
          </button>
        </td>
      </tr>`).join('');
  }

  // Pagination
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
    console.error('[SAMARA] samaraPager tiada — pastikan pagination.js dimuat sebelum portal_cards.js');
  }
}

// =====================================================================
//  MODAL
// =====================================================================
function bukaModal(card) {
  state.mode = card ? 'edit' : 'create';
  state.editId = card?.id || null;
  modalTitle.textContent = card ? 'Kemaskini Kad' : 'Kad Baharu';
  modalAlert.className = 'alert';
  form.reset();

  if (card) {
    form.title.value        = card.title || '';
    form.description.value  = card.description || '';
    form.icon.value         = card.icon || '';
    form.layout_order.value = card.layout_order || 0;
    form.link_url.value     = card.link_url || '';
    form.is_active.checked  = !!card.is_active;
    wrapActive.style.display = '';
  } else {
    form.layout_order.value = 10;
    form.is_active.checked  = true;
    wrapActive.style.display = 'none';
  }
  modal.classList.add('show');
  setTimeout(() => form.title.focus(), 60);
}

function tutupModal() {
  modal.classList.remove('show');
  form.reset();
  modalAlert.className = 'alert';
}

btnTambah?.addEventListener('click', () => bukaModal(null));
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
  const payload = {
    title:        (fd.get('title') || '').toString().trim(),
    description:  (fd.get('description') || '').toString().trim(),
    icon:         (fd.get('icon') || '').toString().trim() || 'ti-bookmark',
    link_url:     (fd.get('link_url') || '').toString().trim() || null,
    layout_order: parseInt(fd.get('layout_order'), 10) || 0,
  };
  if (state.mode === 'edit') payload.is_active = form.is_active.checked;

  try {
    const url = state.mode === 'create'
      ? '/api/admin/portal-cards'
      : '/api/admin/portal-cards/' + state.editId;
    const method = state.mode === 'create' ? 'POST' : 'PATCH';

    const { ok, data } = await jfetch(url, {
      method, headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    if (!ok) {
      modalAlertBox(data?.ralat || 'Gagal menyimpan.', false);
      return;
    }
    toast('Disimpan.');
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
//  ACTIONS
// =====================================================================
body?.addEventListener('click', async (e) => {
  const editBtn = e.target.closest('button[data-edit]');
  if (editBtn) {
    // Cari dari list server (ambil 50 rekod untuk cari spesifik)
    const { data } = await jfetch('/api/admin/portal-cards?page=1&per_page=50');
    const card = (data?.data || []).find(c => c.id === editBtn.dataset.edit);
    if (card) bukaModal(card);
    return;
  }

  const delBtn = e.target.closest('button[data-del]');
  if (delBtn) {
    if (!confirm('Padam kad ini?')) return;
    const { ok } = await jfetch('/api/admin/portal-cards/' + delBtn.dataset.del, { method: 'DELETE' });
    if (ok) { toast('Dipadam.'); muat(); }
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
//  INIT
// =====================================================================
muat();
})();