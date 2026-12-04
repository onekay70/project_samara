/* =====================================================================
   PROJECT SAMARA :: Ikon helper (Tabler lokal via #ti-*)
   Terima: "ti-home" | "home" | emoji | HTML svg sedia ada.
   ===================================================================== */
(() => {
'use strict';

const DEFAULT_ID = 'ti-circle-dot';

/** Peta emoji lama → id sprite Tabler. */
const EMOJI_MAP = {
  '📊': 'ti-layout-dashboard',
  '👥': 'ti-users',
  '👤': 'ti-user',
  '📢': 'ti-speakerphone',
  '📣': 'ti-speakerphone',
  '📋': 'ti-clipboard-list',
  '📝': 'ti-file-text',
  '📄': 'ti-file-text',
  '🎴': 'ti-layout-cards',
  '📌': 'ti-bookmark',
  '🗂️': 'ti-folders',
  '📁': 'ti-folder',
  '📂': 'ti-folder-open',
  '🧭': 'ti-compass',
  '🌐': 'ti-world',
  '⚙️': 'ti-settings',
  '🔧': 'ti-tool',
  '🛠️': 'ti-tools',
  '📦': 'ti-package',
  '🛡️': 'ti-shield-check',
  '🔒': 'ti-lock',
  '🔑': 'ti-key',
  '📧': 'ti-mail',
  '✉️': 'ti-mail',
  '🏠': 'ti-home',
  '🔍': 'ti-search',
  '➕': 'ti-plus',
  '🗑️': 'ti-trash',
  '✅': 'ti-circle-check',
  '❌': 'ti-x',
  '👑': 'ti-crown',
  '🎖️': 'ti-certificate',
  '🎭': 'ti-masks-theater',
  '🔹': 'ti-circle-dot',
  '🔗': 'ti-link',
  '🖨️': 'ti-printer',
  '🗓️': 'ti-calendar',
  '📅': 'ti-calendar',
  '🕒': 'ti-clock',
  '📈': 'ti-chart-bar',
  '🗄️': 'ti-database',
  '🖥️': 'ti-device-desktop',
  '🧩': 'ti-puzzle',
  '🧪': 'ti-flask',
  '🚀': 'ti-rocket',
  '⭐': 'ti-star',
  '🏷️': 'ti-tag',
  '👁️': 'ti-eye',
  'ℹ️': 'ti-info-circle',
  '⚠️': 'ti-alert-triangle',
  '❓': 'ti-help',
  '🗺️': 'ti-map',
  '🏢': 'ti-building',
  '🏛️': 'ti-building-community',
  '📐': 'ti-adjustments',
  '🎨': 'ti-palette',
  '📜': 'ti-file-description',
  '📬': 'ti-mailbox',
  '🔐': 'ti-shield-lock',
  '🪪': 'ti-id-badge-2',
  '📶': 'ti-activity',
  '⏱️': 'ti-history',
  '🧾': 'ti-clipboard-data',
  '📇': 'ti-cards',
  '📚': 'ti-notebook',
  '🗒️': 'ti-notes',
  '🔌': 'ti-api-app',
  '🧰': 'ti-tools',
  '🧱': 'ti-stack-2',
  '🪄': 'ti-sparkles',
};

const TITLE_HINTS = [
  [/dashboard|utama/i, 'ti-layout-dashboard'],
  [/pengguna|user/i, 'ti-users'],
  [/pengumuman|announce/i, 'ti-speakerphone'],
  [/audit/i, 'ti-clipboard-list'],
  [/portal.?card|kad/i, 'ti-layout-cards'],
  [/lookup|rujukan|kod/i, 'ti-folders'],
  [/menu/i, 'ti-compass'],
  [/cms|halaman|page/i, 'ti-file-text'],
  [/tetapan|setting/i, 'ti-settings'],
  [/portal/i, 'ti-world'],
  [/mail|emel|smtp/i, 'ti-mail'],
  [/mfa|totp|2fa/i, 'ti-shield-lock'],
  [/letterhead|kop/i, 'ti-printer'],
  [/modul|wizard/i, 'ti-puzzle'],
  [/inventori|aset|stock/i, 'ti-package'],
  [/aduan/i, 'ti-alert-triangle'],
  [/dokumen/i, 'ti-file-description'],
  [/laporan|report/i, 'ti-report-analytics'],
  [/integrasi|api|webhook/i, 'ti-api-app'],
  [/jabatan|org/i, 'ti-building'],
  [/notis/i, 'ti-bell'],
  [/penyelenggaraan|maintenance/i, 'ti-tool'],
  [/peminjaman|tempahan/i, 'ti-calendar'],
];

function normalizeId(raw) {
  if (!raw) return DEFAULT_ID;
  let s = String(raw).trim();
  if (!s) return DEFAULT_ID;
  if (s.startsWith('<')) return null; // HTML sedia — caller handle
  if (EMOJI_MAP[s]) return EMOJI_MAP[s];
  // buang variation selector / ZWJ noise pada emoji tunggal
  const bare = s.replace(/\uFE0F/g, '');
  if (EMOJI_MAP[bare]) return EMOJI_MAP[bare];
  if (EMOJI_MAP[bare + '\uFE0F']) return EMOJI_MAP[bare + '\uFE0F'];

  s = s.replace(/^#/, '');
  if (s.startsWith('ti-')) return s;
  // nama fail / slug
  if (/^[a-z0-9]+(?:-[a-z0-9]+)*$/i.test(s)) return 'ti-' + s.toLowerCase();
  return DEFAULT_ID;
}

function resolveId(icon, title) {
  if (icon && String(icon).trim().startsWith('<')) return null;
  const fromIcon = icon ? normalizeId(icon) : null;
  if (fromIcon && fromIcon !== DEFAULT_ID) return fromIcon;
  if (title) {
    for (const [re, id] of TITLE_HINTS) {
      if (re.test(String(title))) return id;
    }
  }
  return fromIcon || DEFAULT_ID;
}

function svg(id, cls = 'si si-sm') {
  const safe = String(id || DEFAULT_ID).replace(/[^a-z0-9_-]/gi, '') || DEFAULT_ID;
  return `<svg class="${cls}" aria-hidden="true"><use href="#${safe}"></use></svg>`;
}

function html(icon, { title = '', cls = 'si si-sm', wrapClass = 'side-icon' } = {}) {
  const raw = String(icon ?? '').trim();
  if (raw.startsWith('<')) return raw;
  const id = resolveId(raw, title);
  const inner = svg(id, cls);
  return wrapClass ? `<span class="${wrapClass}">${inner}</span>` : inner;
}

window.samaraIcons = {
  DEFAULT_ID,
  EMOJI_MAP,
  normalizeId,
  resolveId,
  svg,
  html,
};
})();
