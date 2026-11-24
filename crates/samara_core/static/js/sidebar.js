/* =====================================================================
   PROJECT SAMARA :: Dynamic Sidebar + Role Switcher
   ===================================================================== */
(() => {
'use strict';

const host = document.getElementById('sidebar');
if (!host) return;

const STORAGE_KEY = 'samara-active-role';

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c =>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

// URL selamat: laluan dalaman (/...) atau http(s):// sahaja
const safeUrl = (u) => {
  const s = String(u ?? '').trim();
  if (!s || /[\s\\\u0000-\u001f]/.test(s)) return '#';
  if (s.startsWith('/')) return s.startsWith('//') ? '#' : s;
  return /^https?:\/\/.+/i.test(s) ? s : '#';
};

const currentPath = location.pathname;

function iconHTML(icon) {
  if (!icon) return '';
  if (icon.trim().startsWith('<')) return icon;
  return `<span class="side-icon">${esc(icon)}</span>`;
}

function buildItem(node, level = 0) {
  const hasChildren = node.children && node.children.length;
  const url = String(node.url || '');
  const isActive = !!url && (currentPath === url
    || (url !== '/' && currentPath.startsWith(url + '/')));

  if (hasChildren) {
    return `
      <div class="side-group">
        <button type="button" class="side-link side-group-head">
          ${iconHTML(node.icon)}
          <span class="side-text">${esc(node.title)}</span>
          <svg class="side-chev" width="12" height="12" viewBox="0 0 24 24" fill="none"
               stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <polyline points="6 9 12 15 18 9"/>
          </svg>
        </button>
        <div class="side-children">
          ${node.children.map(c => buildItem(c, level + 1)).join('')}
        </div>
      </div>`;
  }

  return `
    <a href="${esc(safeUrl(node.url))}" class="side-link ${isActive ? 'active' : ''}"
       style="padding-left: ${16 + level * 12}px;">
      ${iconHTML(node.icon)}
      <span class="side-text">${esc(node.title)}</span>
    </a>`;
}

// =====================================================================
//  Role Switcher UI (muncul bila user ada >1 role)
// =====================================================================
function buildRoleSwitcher(roles, activeRole) {
  if (!roles || roles.length <= 1) return '';

  // Filter: hanya tunjuk role yang ada sekurang-kurangnya 1 menu
  // "Semua Peranan" sentiasa ada
  const rolesWithMenu = roles.filter(r => (r.menu_count ?? 0) > 0);

  // Kalau hanya 1 role tinggal & role itu sama dgn activeRole → no switcher
  if (rolesWithMenu.length <= 1 && !activeRole) return '';

  const isAll = !activeRole;
  return `
    <div class="role-switcher">
      <div class="role-switcher-label">Paparan Menu</div>
      <button type="button" class="role-switcher-btn" id="role-switcher-btn">
        <span class="role-switcher-icon">🎭</span>
        <span class="role-switcher-text">${
          isAll
            ? 'Semua Peranan'
            : esc(rolesWithMenu.find(r => r.kod === activeRole)?.label || activeRole)
        }</span>
        <svg class="role-switcher-chev" width="10" height="10" viewBox="0 0 24 24" fill="none"
             stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polyline points="6 9 12 15 18 9"/>
        </svg>
      </button>
      <div class="role-switcher-menu" id="role-switcher-menu">
        <div class="role-switcher-item ${isAll ? 'active' : ''}" data-role="">
          <span class="role-switcher-icon">🎭</span>
          <span>Semua Peranan</span>
        </div>
        ${rolesWithMenu.map(r => `
          <div class="role-switcher-item ${r.kod === activeRole ? 'active' : ''}" data-role="${esc(r.kod)}">
            <span class="role-switcher-icon">${roleIcon(r.kod)}</span>
            <span>${esc(r.label)}</span>
            <span style="margin-left:auto; font-size:11px; color:var(--text-3);">${r.menu_count}</span>
          </div>
        `).join('')}
      </div>
    </div>`;
}

const roleIcon = (kod) => window.samaraRoles?.icon(kod) ?? '🔹';

// =====================================================================
//  Render
// =====================================================================
let state = { roles: [], active: null, tree: [] };

async function render() {
  try {
    const active = localStorage.getItem(STORAGE_KEY) || '';
    const qs = active ? `?active_role=${encodeURIComponent(active)}` : '';

    const r = await fetch('/api/menus/me' + qs, { credentials: 'same-origin' });
    if (!r.ok) {
      host.innerHTML = '<div class="side-empty">—</div>';
      return;
    }
    const data = await r.json();
    state.roles  = data.menus || [];
    state.active = data.active_role;
    state.tree   = data.tree || [];

    // Role switcher sentiasa muncul (kalau user ada >1 role)
    const switcherHTML = buildRoleSwitcher(state.roles, state.active);

    // Menu — kalau kosong, papar mesej dalam
    let menuHTML = '';
    if (!state.tree.length) {
      const activeLabel = state.active
        ? state.roles.find(r => r.kod === state.active)?.label || state.active
        : 'Semua Peranan';
      menuHTML = `
        <div class="side-empty">
          <div style="font-size:20px; margin-bottom:8px;">📭</div>
          <div style="font-weight:500; color:var(--text-2); margin-bottom:4px;">
            Tiada menu untuk "${esc(activeLabel)}"
          </div>
          <div style="font-size:12px;">
            Tukar peranan di atas untuk lihat menu lain.
          </div>
        </div>
      `;
    } else {
      menuHTML = state.tree.map(n => buildItem(n)).join('');
    }

    host.innerHTML = switcherHTML + menuHTML;

    // Toggle kumpulan
    host.querySelectorAll('.side-group-head').forEach(head => {
      head.addEventListener('click', () => {
        head.parentElement.classList.toggle('open');
      });
    });

    // Auto-expand child aktif
    host.querySelectorAll('.side-group').forEach(g => {
      if (g.querySelector('.side-link.active')) g.classList.add('open');
    });

    // Role switcher events
    const switcherBtn  = host.querySelector('#role-switcher-btn');
    const switcherMenu = host.querySelector('#role-switcher-menu');

    switcherBtn?.addEventListener('click', (e) => {
      e.stopPropagation();
      switcherMenu.classList.toggle('show');
    });

    switcherMenu?.querySelectorAll('.role-switcher-item').forEach(item => {
      item.addEventListener('click', () => {
        const role = item.dataset.role || '';
        if (role) localStorage.setItem(STORAGE_KEY, role);
        else      localStorage.removeItem(STORAGE_KEY);

        // Reload page supaya menu + content segar
        location.reload();
      });
    });

    document.addEventListener('click', () => {
      switcherMenu?.classList.remove('show');
    });

  } catch (e) {
    console.error('[SAMARA] sidebar error:', e);
    host.innerHTML = '<div class="side-empty">Ralat memuat menu.</div>';
  }
}

render();
})();