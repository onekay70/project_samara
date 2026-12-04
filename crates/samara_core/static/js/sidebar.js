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

function iconHTML(icon, title) {
  if (window.samaraIcons) return window.samaraIcons.html(icon, { title, cls: 'si si-sm', wrapClass: 'side-icon' });
  if (!icon) return '';
  if (String(icon).trim().startsWith('<')) return icon;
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
          ${iconHTML(node.icon, node.title)}
          <span class="side-text">${esc(node.title)}</span>
          <svg class="si side-chev" aria-hidden="true"><use href="#ti-chevron-down"></use></svg>
        </button>
        <div class="side-children">
          ${node.children.map(c => buildItem(c, level + 1)).join('')}
        </div>
      </div>`;
  }

  return `
    <a href="${esc(safeUrl(node.url))}" class="side-link ${isActive ? 'active' : ''}"
       style="padding-left: ${16 + level * 12}px;">
      ${iconHTML(node.icon, node.title)}
      <span class="side-text">${esc(node.title)}</span>
    </a>`;
}

// =====================================================================
//  Role Switcher UI (muncul bila user ada >1 role)
// =====================================================================
function buildRoleSwitcher(roles, activeRole, { canPreview = false } = {}) {
  const rolesWithMenu = (roles || []).filter(r => (r.menu_count ?? 0) > 0);
  // Super Admin / preview: sentiasa tunjuk dropdown. Lain: hanya jika >1 peranan.
  if (!canPreview && rolesWithMenu.length <= 1) return '';

  const isAll = !activeRole;
  const currentLabel = isAll
    ? (canPreview ? 'Semua menu' : 'Semua Peranan')
    : (rolesWithMenu.find(r => r.kod === activeRole)?.label || activeRole);

  return `
    <div class="role-switcher">
      <div class="role-switcher-label">Paparan menu</div>
      <button type="button" class="role-switcher-btn" id="role-switcher-btn">
        <span class="role-switcher-icon">${roleIconSvg(activeRole || undefined)}</span>
        <span class="role-switcher-text">${esc(currentLabel)}</span>
        <svg class="si si-sm role-switcher-chev" aria-hidden="true"><use href="#ti-chevron-down"></use></svg>
      </button>
      <div class="role-switcher-menu" id="role-switcher-menu">
        ${canPreview ? `
        <div class="role-switcher-item ${isAll ? 'active' : ''}" data-role="__all__">
          <span class="role-switcher-icon">${roleIconSvg()}</span>
          <span>Semua menu</span>
          <span style="margin-left:auto;font-size:11px;color:var(--text-3);">sokongan</span>
        </div>` : (rolesWithMenu.length > 1 ? `
        <div class="role-switcher-item ${isAll ? 'active' : ''}" data-role="__all__">
          <span class="role-switcher-icon">${roleIconSvg()}</span>
          <span>Semua Peranan</span>
        </div>` : '')}
        ${rolesWithMenu.map(r => `
          <div class="role-switcher-item ${r.kod === activeRole ? 'active' : ''}" data-role="${esc(r.kod)}">
            <span class="role-switcher-icon">${roleIconSvg(r.kod)}</span>
            <span>${esc(r.label)}</span>
            <span style="margin-left:auto; font-size:11px; color:var(--text-3);">${r.menu_count}</span>
          </div>
        `).join('')}
      </div>
    </div>`;
}

const roleIconSvg = (kod) => {
  const raw = window.samaraRoles?.icon(kod) ?? 'ti-masks-theater';
  if (window.samaraIcons) return window.samaraIcons.html(raw, { cls: 'si si-sm', wrapClass: '' });
  return esc(raw);
};

// =====================================================================
//  Render
// =====================================================================
let state = { roles: [], active: null, tree: [] };

async function render() {
  try {
    let stored = localStorage.getItem(STORAGE_KEY);
    // null → biar server lalai (SUPER_ADMIN untuk Super Admin)
    // __all__ → semua menu; lain → filter ketat
    const qs = stored
      ? `?active_role=${encodeURIComponent(stored)}`
      : '';

    const r = await fetch('/api/menus/me' + qs, { credentials: 'same-origin' });
    if (!r.ok) {
      host.innerHTML = '<div class="side-empty">—</div>';
      return;
    }
    const data = await r.json();
    state.roles  = data.menus || [];
    state.active = data.active_role;
    state.tree   = data.tree || [];
    const canPreview = !!data.can_preview;

    if (canPreview && stored == null && data.default_role) {
      localStorage.setItem(STORAGE_KEY, data.default_role);
      stored = data.default_role;
    }

    const viewActive = stored === '__all__' ? null : (state.active || stored);
    const switcherHTML = buildRoleSwitcher(state.roles, viewActive, { canPreview });

    let menuHTML = '';
    if (!state.tree.length) {
      const activeLabel = state.active
        ? state.roles.find(r => r.kod === state.active)?.label || state.active
        : 'Semua';
      menuHTML = `
        <div class="side-empty">
          <div class="si-wrap" style="margin:0 auto 10px;">
            <svg class="si" aria-hidden="true"><use href="#ti-folder-open"></use></svg>
          </div>
          <div style="font-weight:500; color:var(--text-2); margin-bottom:4px;">
            Tiada menu untuk "${esc(activeLabel)}"
          </div>
          <div style="font-size:12px;">
            Tukar paparan peranan di atas.
          </div>
        </div>
      `;
    } else {
      menuHTML = state.tree.map(n => buildItem(n)).join('');
    }

    host.innerHTML = switcherHTML + menuHTML;

    host.querySelectorAll('.side-group-head').forEach(head => {
      head.addEventListener('click', () => {
        head.parentElement.classList.toggle('open');
      });
    });

    host.querySelectorAll('.side-group').forEach(g => {
      if (g.querySelector('.side-link.active')) g.classList.add('open');
    });

    const switcherBtn  = host.querySelector('#role-switcher-btn');
    const switcherMenu = host.querySelector('#role-switcher-menu');

    switcherBtn?.addEventListener('click', (e) => {
      e.stopPropagation();
      switcherMenu.classList.toggle('show');
    });

    switcherMenu?.querySelectorAll('.role-switcher-item').forEach(item => {
      item.addEventListener('click', () => {
        const role = item.dataset.role || '';
        if (!role || role === '__all__') localStorage.setItem(STORAGE_KEY, '__all__');
        else localStorage.setItem(STORAGE_KEY, role);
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