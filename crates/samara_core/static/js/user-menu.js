/* =====================================================================
   PROJECT SAMARA :: User Menu (Dropdown + Profil Saya Modal)
   Auto-mount bila jumpa <div class="user-menu"></div> dalam header.
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);

// ---- Elemen host ----
const host = document.querySelector('.user-menu');
if (!host) return;   // Tiada host → tak mount

// ---- Utiliti ----
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

const initialOf = (nama) => {
  const s = (nama || '').trim();
  if (!s) return '?';
  return s.split(/\s+/).slice(0, 2).map(w => w[0]?.toUpperCase() || '').join('');
};

const labelRole = (r) => window.samaraRoles.label(r);

// ---- State ----
let currentUser = null;

// =====================================================================
//  Bina HTML dropdown
// =====================================================================
host.innerHTML = `
  <button type="button" class="user-menu-btn" id="user-menu-btn" aria-label="Menu pengguna">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none"
         stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/>
      <circle cx="12" cy="7" r="4"/>
    </svg>
  </button>
  <div class="user-menu-panel" id="user-menu-panel">
    <div class="user-menu-head">
      <div class="name" id="um-nama">—</div>
      <div class="role" id="um-role">—</div>
    </div>
    <div class="user-menu-items">
      <a class="user-menu-item" id="um-profil">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none"
             stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/>
          <circle cx="12" cy="7" r="4"/>
        </svg>
        <span>Profil Saya</span>
      </a>
      <div class="user-menu-sep"></div>
      <a class="user-menu-item danger" id="um-logout">
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none"
             stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/>
          <polyline points="16 17 21 12 16 7"/>
          <line x1="21" y1="12" x2="9" y2="12"/>
        </svg>
        <span>Log Keluar</span>
      </a>
    </div>
  </div>
`;

// =====================================================================
//  Bina HTML modal profil
// =====================================================================
const modalWrap = document.createElement('div');
modalWrap.className = 'modal-backdrop';
modalWrap.id = 'modal-profil';
modalWrap.innerHTML = `
  <div class="modal" role="dialog" aria-modal="true" style="max-width:520px;">
    <div class="modal-head">
      <div>
        <h3>Profil Saya</h3>
        <p>Kemaskini maklumat peribadi anda.</p>
      </div>
      <button class="modal-close" data-close>&times;</button>
    </div>

    <div class="modal-body">
      <div id="profil-alert" class="alert"></div>

      <form id="form-profil" autocomplete="off">
        <div class="field">
          <label>Nama Penuh *</label>
          <input name="nama_penuh" required minlength="3" />
        </div>

        <div class="grid-2">
          <div class="field">
            <label>Emel</label>
            <input name="emel" readonly />
            <div class="hint">Emel tidak boleh dikemaskini.</div>
          </div>
          <div class="field">
            <label>No. Telefon</label>
            <input name="no_telefon" placeholder="012-3456789" />
          </div>
        </div>

        <div class="grid-2">
          <div class="field">
            <label>No. Kad Pengenalan</label>
            <input name="no_kp" placeholder="900101-14-5566" />
          </div>
          <div class="field">
            <label>Jabatan</label>
            <input name="jabatan" placeholder="Unit / Bahagian" />
          </div>
        </div>

        <div id="profil-alamat"></div>
      </form>
    </div>

    <div class="modal-foot">
      <button class="btn btn-secondary" data-close>Batal</button>
      <button class="btn btn-primary" id="btn-simpan-profil">Simpan</button>
    </div>
  </div>
`;
document.body.appendChild(modalWrap);

// ---- Rujukan elemen ----
const btn       = $('user-menu-btn');
const panel     = $('user-menu-panel');
const umNama    = $('um-nama');
const umRole    = $('um-role');
const itemProfil= $('um-profil');
const itemLogout= $('um-logout');

const modal     = $('modal-profil');
const modalAlert= $('profil-alert');
const form      = $('form-profil');
const btnSimpan = $('btn-simpan-profil');

// =====================================================================
//  Posisi panel di bawah butang
// =====================================================================
function positionPanel() {
  const r = btn.getBoundingClientRect();
  const isMobile = window.innerWidth < 768;

  panel.style.top = (r.bottom + 8) + 'px';

  if (isMobile) {
    panel.style.left  = '12px';
    panel.style.right = '12px';
    panel.style.width = 'auto';
  } else {
    panel.style.left  = 'auto';
    panel.style.right = (window.innerWidth - r.right) + 'px';
    panel.style.width = '240px';
  }
}

// =====================================================================
//  Toggle panel
// =====================================================================
btn.addEventListener('click', (e) => {
  e.stopPropagation();
  const isOpen = panel.classList.toggle('show');
  if (isOpen) positionPanel();
});

document.addEventListener('click', (e) => {
  if (!panel.classList.contains('show')) return;
  if (!panel.contains(e.target) && !btn.contains(e.target)) {
    panel.classList.remove('show');
  }
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') panel.classList.remove('show');
});

window.addEventListener('resize', () => {
  if (panel.classList.contains('show')) positionPanel();
});
window.addEventListener('scroll', () => {
  if (panel.classList.contains('show')) positionPanel();
}, { passive: true });

// =====================================================================
//  Log Keluar
// =====================================================================
itemLogout.addEventListener('click', async (e) => {
  e.preventDefault();
  try {
    await fetch('/api/auth/logout', { method: 'POST', credentials: 'same-origin' });
  } catch {}
  location.href = '/';
});

// =====================================================================
//  Modal Profil
// =====================================================================
function bukaModal() {
  if (!currentUser) {
    // Ambil data dahulu kalau belum ada
    muatProfil().then(() => {
      modal.classList.add('show');
      setTimeout(() => form.nama_penuh?.focus(), 60);
    });
    return;
  }
  isiForm(currentUser);
  modal.classList.add('show');
  setTimeout(() => form.nama_penuh?.focus(), 60);
}

function tutupModal() {
  modal.classList.remove('show');
  modalAlert.className = 'alert';
}

itemProfil.addEventListener('click', (e) => {
  e.preventDefault();
  panel.classList.remove('show');
  bukaModal();
});

modal.querySelectorAll('[data-close]').forEach(el =>
  el.addEventListener('click', tutupModal));
modal.addEventListener('click', (e) => {
  if (e.target === modal) tutupModal();
});
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && modal.classList.contains('show')) tutupModal();
});

// Pemilih alamat dimuat atas permintaan (skrip tidak perlu ada dalam setiap templat)
let addrPicker = null;
function muatPickerAlamat() {
  if (addrPicker) return Promise.resolve(addrPicker);
  const mount = () => (addrPicker = window.samaraAddress.mount($('profil-alamat')));
  if (window.samaraAddress) return Promise.resolve(mount());
  return new Promise((resolve) => {
    const s = document.createElement('script');
    s.src = '/static/js/address-picker.js';
    s.onload = () => resolve(mount());
    s.onerror = () => resolve(null);
    document.head.appendChild(s);
  });
}

function isiForm(u) {
  form.nama_penuh.value = u.nama_penuh || '';
  form.emel.value       = u.emel       || '';
  form.no_telefon.value = u.no_telefon || '';
  form.no_kp.value      = u.no_kp      || '';
  form.jabatan.value    = u.jabatan    || '';
  muatPickerAlamat().then((p) => p && p.set(u));
}

async function muatProfil() {
  try {
    const r = await fetch('/api/auth/profile', { credentials: 'same-origin' });
    if (!r.ok) {
      modalAlert.textContent = 'Gagal memuat profil.';
      modalAlert.className = 'alert show alert-error';
      return;
    }
    currentUser = await r.json();
    isiForm(currentUser);
  } catch {
    modalAlert.textContent = 'Ralat rangkaian.';
    modalAlert.className = 'alert show alert-error';
  }
}

btnSimpan.addEventListener('click', async () => {
  if (!form.reportValidity()) return;
  btnSimpan.disabled = true;
  const prev = btnSimpan.textContent;
  btnSimpan.textContent = 'Menyimpan...';

  const fd = new FormData(form);
  const payload = {
    nama_penuh: (fd.get('nama_penuh') || '').toString().trim(),
    no_telefon: (fd.get('no_telefon') || '').toString().trim() || null,
    no_kp:      (fd.get('no_kp')      || '').toString().trim() || null,
    jabatan:    (fd.get('jabatan')    || '').toString().trim() || null,
    // Jika pemilih gagal dimuat, kekalkan alamat sedia ada (jangan terpadam)
    ...(addrPicker ? addrPicker.get() : {
      alamat: currentUser?.alamat ?? null,
      negeri_kod: currentUser?.negeri_kod ?? null,
      bandar_kod: currentUser?.bandar_kod ?? null,
      poskod:     currentUser?.poskod     ?? null,
    }),
  };

  try {
    const r = await fetch('/api/auth/profile', {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify(payload),
    });
    const d = await r.json();

    if (!r.ok) {
      modalAlert.textContent = d.ralat || 'Gagal menyimpan.';
      modalAlert.className = 'alert show alert-error';
      return;
    }

    modalAlert.textContent = '✅ ' + d.mesej;
    modalAlert.className = 'alert show alert-ok';

    // Update header + state
    if (currentUser) Object.assign(currentUser, payload, { nama_penuh: d.nama_penuh });
    umNama.textContent = d.nama_penuh;
    updateAvatar(d.nama_penuh);

    setTimeout(tutupModal, 700);
  } catch {
    modalAlert.textContent = 'Ralat rangkaian.';
    modalAlert.className = 'alert show alert-error';
  } finally {
    btnSimpan.disabled = false;
    btnSimpan.textContent = prev;
  }
});

// =====================================================================
//  Avatar initial (opsional — jika user nak avatar berhuruf)
// =====================================================================
function updateAvatar(nama) {
  // Kalau nak ganti icon SVG dengan huruf awal nama, uncomment baris di bawah:
  // btn.innerHTML = `<span class="user-menu-initial">${esc(initialOf(nama))}</span>`;
}

// =====================================================================
//  Init — ambil info pengguna untuk header
// =====================================================================
(async () => {
  try {
    const r = await fetch('/api/auth/me', { credentials: 'same-origin' });
    if (!r.ok) return;
    const u = await r.json();
    await window.samaraRoles.ready;

    // `/api/auth/me` pulangkan { id, nama_penuh, role } (bukan profile penuh)
    umNama.textContent = u.nama_penuh || '—';
    umRole.textContent = labelRole(u.role);
    updateAvatar(u.nama_penuh);
  } catch {}
})();

})();