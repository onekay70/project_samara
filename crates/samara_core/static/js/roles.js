/* =====================================================================
   PROJECT SAMARA :: Peranan (label, ikon, badge) — satu sumber sahaja.
   Peranan ialah DATA (jadual `roles`), jadi senarai dimuat dari /api/roles.
   Nilai lalai di bawah hanya untuk peranan teras & ikon; peranan lain
   (ditambah oleh aplikasi) dikira daripada label/tahap yang dipulangkan API.
   Muatkan SEBELUM skrip lain yang menggunakan peranan; guna
   `await samaraRoles.ready` sebelum membina senarai pilihan.
   ===================================================================== */
(() => {
'use strict';

const CORE = {
  SUPER_ADMIN:     { label: 'Super Admin',     short: 'SA',  icon: 'ti-crown',       badge: 'badge-super'   },
  PEGAWAI:         { label: 'Pegawai',         short: 'PGW', icon: 'ti-certificate', badge: 'badge-pegawai' },
  PENGGUNA_LUARAN: { label: 'Pengguna Luaran', short: 'PL',  icon: 'ti-user',        badge: 'badge-luaran'  },
};
const CORE_TAHAP = { SUPER_ADMIN: 100, PEGAWAI: 50, PENGGUNA_LUARAN: 10 };

// kod -> { label, short, icon, badge, tahap, is_super }
const ROLES = {};
for (const [k, v] of Object.entries(CORE)) ROLES[k] = { ...v, tahap: CORE_TAHAP[k], is_super: k === 'SUPER_ADMIN' };

const initials = (label, kod) => {
  const w = String(label || kod || '').trim().split(/[\s_]+/).filter(Boolean);
  const s = (w.length > 1 ? w.map((x) => x[0]).join('') : String(label || kod).slice(0, 3)).toUpperCase();
  return s.slice(0, 3);
};

function merge(list) {
  for (const r of list) {
    const base = CORE[r.kod] || {};
    ROLES[r.kod] = {
      label:    r.label || base.label || r.kod,
      short:    base.short || initials(r.label, r.kod),
      icon:     base.icon  || 'ti-circle-dot',
      badge:    base.badge || (r.is_super || r.tahap >= 100 ? 'badge-super'
                              : r.tahap >= 50 ? 'badge-pegawai' : 'badge-luaran'),
      tahap:    Number(r.tahap) || 0,
      is_super: !!r.is_super,
    };
  }
}

const sorted = () => Object.entries(ROLES)
  .sort((a, b) => b[1].tahap - a[1].tahap || a[0].localeCompare(b[0]))
  .map(([kod, v]) => ({ kod, ...v }));

const ready = fetch('/api/roles', { credentials: 'same-origin' })
  .then((r) => (r.ok ? r.json() : []))
  .then((list) => { if (Array.isArray(list)) merge(list); })
  .catch(() => {});

const el = (tag, attrs = {}, text) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (text != null) e.textContent = text;
  return e;
};

window.samaraRoles = {
  all:        ROLES,
  ready,
  list:       sorted,
  label:      (r) => ROLES[r]?.label ?? r ?? '',
  short:      (r) => ROLES[r]?.short ?? initials(r, r),
  icon:       (r) => ROLES[r]?.icon  ?? 'ti-circle-dot',
  badgeClass: (r) => ROLES[r]?.badge ?? 'badge-luaran',
  // Susunan paparan: tahap tertinggi dahulu (0 = tertinggi)
  order:      (r) => { const i = sorted().findIndex((x) => x.kod === r); return i < 0 ? 99 : i; },
  isSuper:    (r) => !!ROLES[r]?.is_super,

  /** Bina senarai kotak semak peranan (textContent sahaja, selamat XSS). */
  renderChecks(container, { name = 'roles', withIcon = false } = {}) {
    container.textContent = '';
    for (const r of sorted()) {
      const row = el('label', { class: 'checkbox-row' });
      row.appendChild(el('input', { type: 'checkbox', name, value: r.kod }));
      if (withIcon && window.samaraIcons) {
        const wrap = el('span', { class: 'role-check-icon', style: 'display:inline-flex;align-items:center;gap:6px;' });
        wrap.innerHTML = window.samaraIcons.svg(window.samaraIcons.resolveId(r.icon), 'si si-sm');
        wrap.appendChild(el('span', {}, r.label));
        row.appendChild(wrap);
      } else {
        row.appendChild(el('span', {}, r.label));
      }
      container.appendChild(row);
    }
  },

  /** Isi <select> dengan semua peranan selepas pilihan pertama sedia ada. */
  fillSelect(select) {
    [...select.querySelectorAll('option[data-role]')].forEach((o) => o.remove());
    for (const r of sorted()) {
      const o = el('option', { value: r.kod, 'data-role': '1' }, r.label);
      select.appendChild(o);
    }
  },
};
})();
