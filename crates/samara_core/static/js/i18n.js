/* =====================================================================
   PROJECT SAMARA :: i18n (BM / EN)
   ===================================================================== */
(() => {
'use strict';

const STORAGE_KEY = 'samara-lang';

function appName() {
  return (document.querySelector('.brand-name')?.textContent || 'PROJECT SAMARA').trim();
}

const DICT = {
  ms: {
    // Nav & umum
    'nav.home':         'Utama',
    'nav.register':     'Daftar',
    'nav.login':        'Log Masuk',
    'nav.logout':       'Log Keluar',
    'nav.dashboard':    'Dashboard',
    'nav.users':        'Pengguna',
    'nav.audit':        'Audit',
    'nav.announcements':'Pengumuman',
    'nav.forgot':       'Lupa Kata Laluan',
    'nav.back_home':    '← Kembali ke Utama',

    // Portal
    'portal.hero_title': 'Selamat Datang ke Portal SAMARA',
    'portal.hero_sub':   'Platform bersepadu untuk pendaftaran pengguna, pengurusan sistem, dan kawalan akses berasaskan peranan.',
    'portal.btn_register':'Daftar Sekarang',
    'portal.btn_login':  'Log Masuk',
    'portal.card1_title':'📝 Pendaftaran Awam',
    'portal.card1_body': 'Pengguna luaran boleh mendaftar terus. Kata laluan sementara dijana automatik dan dihantar melalui emel.',
    'portal.card2_title':'🛡️ Keselamatan Berlapis',
    'portal.card2_body': 'Session cookie HttpOnly, security headers, dan rate-limiting pada endpoint sensitif.',
    'portal.card3_title':'👥 RBAC',
    'portal.card3_body': 'Peranan berperingkat: Super Admin, Pegawai, dan Pengguna Luaran.',

    // Login
    'login.title':       'Log Masuk',
    'login.sub':         'Masukkan kredensial untuk mengakses sistem.',
    'login.email':       'Emel',
    'login.password':    'Kata Laluan',
    'login.captcha':     'Pengesahan Keselamatan',
    'login.captcha_ph':  'Jawapan',
    'login.submit':      'Log Masuk',
    'login.sso':         'Log masuk dengan SSO',
    'login.forgot':      'Lupa kata laluan?',
    'login.register':    'Daftar akaun',

    // Footer
    'footer.copy':       '© 2025 ' + appName() + ' — Hak Cipta Terpelihara',
    'footer.active':     'pelawat sedang aktif',
    'footer.total':      'jumlah pelawat',

    // Umum
    'common.close':      'Tutup',
    'common.save':       'Simpan',
    'common.cancel':     'Batal',
    'common.edit':       'Kemaskini',
    'common.delete':     'Padam',
    'common.search':     'Cari...',
    'common.loading':    'Memuatkan...',
    'common.no_data':    'Tiada rekod.',
    'common.new':        '+ Rekod baharu',
    'common.csv':        'CSV',
    'common.print':      'Cetak',

    'a11y.skip':         'Langkau ke kandungan',
    'nav.notifications': 'Notifikasi',

    'login.mfa':         'Kod MFA (jika diaktifkan)',
    'login.mfa_ph':      '6 digit — kosongkan jika tiada MFA',

    'reg.sub':           'Modul registry — CRUD bersama (carian, paginasi, soft-delete).',
    'reg.search':        'Cari…',
    'reg.jabatan_ph':    'Jabatan…',
    'reg.jabatan':       'Jabatan',
    'reg.lupus_only':    'Layak lupus sahaja',
    'reg.lupus_badge':   'Layak lupus',
    'reg.retention_btn': 'Retensi…',
    'reg.total':         'Jumlah:',
    'reg.modal_new':     'Rekod baharu',
    'reg.modal_edit':    'Kemaskini rekod',
    'reg.modal_sub':     'Isi medan modul.',

    'wz.title':          'Wizard Module Registry',
    'wz.sub':            'Cipta modul CRUD ringkas (jadual + menu + kebenaran) tanpa terminal. Super Admin sahaja.',
    'wz.preview':        'Pratonton SQL',
    'wz.create':         'Cipta modul',

    'audit.title':       'Audit & Log Sistem',
    'audit.sub':         'Jejak aktiviti pengguna, log emel, eksport CSV dan penahanan rekod lama.',
    'audit.export':      'Eksport CSV',

    'user.title':        'Senarai Pengguna',
    'user.sub':          'Urus akaun pegawai dan pentadbir.',
  },
  en: {
    'nav.home':         'Home',
    'nav.register':     'Register',
    'nav.login':        'Log In',
    'nav.logout':       'Log Out',
    'nav.dashboard':    'Dashboard',
    'nav.users':        'Users',
    'nav.audit':        'Audit',
    'nav.announcements':'Announcements',
    'nav.forgot':       'Forgot Password',
    'nav.back_home':    '← Back to Home',

    'portal.hero_title': 'Welcome to the SAMARA Portal',
    'portal.hero_sub':   'An integrated platform for user registration, system management, and role-based access control.',
    'portal.btn_register':'Register Now',
    'portal.btn_login':  'Log In',
    'portal.card1_title':'📝 Public Registration',
    'portal.card1_body': 'External users can register directly. A temporary password is auto-generated and emailed.',
    'portal.card2_title':'🛡️ Layered Security',
    'portal.card2_body': 'HttpOnly session cookies, security headers, and rate-limiting on sensitive endpoints.',
    'portal.card3_title':'👥 RBAC',
    'portal.card3_body': 'Tiered roles: Super Admin, Officer, and External User.',

    'login.title':       'Log In',
    'login.sub':         'Enter your credentials to access the system.',
    'login.email':       'Email',
    'login.password':    'Password',
    'login.captcha':     'Security Check',
    'login.captcha_ph':  'Answer',
    'login.submit':      'Log In',
    'login.sso':         'Sign in with SSO',
    'login.forgot':      'Forgot password?',
    'login.register':    'Register account',

    'footer.copy':       '© 2025 ' + appName() + ' — All Rights Reserved',
    'footer.active':     'visitors online',
    'footer.total':      'total visitors',

    'common.close':      'Close',
    'common.save':       'Save',
    'common.cancel':     'Cancel',
    'common.edit':       'Edit',
    'common.delete':     'Delete',
    'common.search':     'Search...',
    'common.loading':    'Loading...',
    'common.no_data':    'No records.',
    'common.new':        '+ New record',
    'common.csv':        'CSV',
    'common.print':      'Print',

    'a11y.skip':         'Skip to content',
    'nav.notifications': 'Notifications',

    'login.mfa':         'MFA code (if enabled)',
    'login.mfa_ph':      '6 digits — leave blank if no MFA',

    'reg.sub':           'Registry module — shared CRUD (search, pagination, soft-delete).',
    'reg.search':        'Search…',
    'reg.jabatan_ph':    'Department…',
    'reg.jabatan':       'Department',
    'reg.lupus_only':    'Eligible for disposal only',
    'reg.lupus_badge':   'Due for disposal',
    'reg.retention_btn': 'Retention…',
    'reg.total':         'Total:',
    'reg.modal_new':     'New record',
    'reg.modal_edit':    'Edit record',
    'reg.modal_sub':     'Fill in module fields.',

    'wz.title':          'Module Registry Wizard',
    'wz.sub':            'Create a simple CRUD module (table + menu + permissions) without a terminal. Super Admin only.',
    'wz.preview':        'Preview SQL',
    'wz.create':         'Create module',

    'audit.title':       'Audit & System Logs',
    'audit.sub':         'User activity trail, mail logs, CSV export and retention.',
    'audit.export':      'Export CSV',

    'user.title':        'Users',
    'user.sub':          'Manage officer and administrator accounts.',
  },
};

function translate(lang) {
  if (!DICT[lang]) lang = 'ms';
  document.documentElement.lang = lang;
  localStorage.setItem(STORAGE_KEY, lang);

  document.querySelectorAll('[data-i18n]').forEach(el => {
    const k = el.dataset.i18n;
    const v = DICT[lang][k];
    if (v != null) el.textContent = v;
  });

  document.querySelectorAll('[data-i18n-placeholder]').forEach(el => {
    const k = el.dataset.i18nPlaceholder;
    const v = DICT[lang][k];
    if (v != null) el.placeholder = v;
  });

  document.querySelectorAll('[data-i18n-title]').forEach(el => {
    const k = el.dataset.i18nTitle;
    const v = DICT[lang][k];
    if (v != null) el.title = v;
  });

  // Update label butang bahasa
  document.querySelectorAll('.lang-btn-label').forEach(el => {
    el.textContent = lang === 'ms' ? 'BM' : 'EN';
  });

  // Notify other listeners (contoh: theme switcher)
  window.dispatchEvent(new CustomEvent('samara:lang-changed', { detail: { lang } }));
  window.samaraTheme?.remount?.();
}

function toggleLang() {
  const cur = localStorage.getItem(STORAGE_KEY) || 'ms';
  translate(cur === 'ms' ? 'en' : 'ms');
}

function initLang() {
  const saved = localStorage.getItem(STORAGE_KEY);
  const browser = (navigator.language || 'ms').toLowerCase();
  const lang = saved || (browser.startsWith('en') ? 'en' : 'ms');
  translate(lang);

  document.querySelectorAll('.lang-btn').forEach(btn => {
    if (btn.dataset.mounted === '1') return;
    btn.dataset.mounted = '1';
    btn.addEventListener('click', toggleLang);
  });
}

document.addEventListener('DOMContentLoaded', initLang);
window.samaraI18n = { translate, toggleLang, t: (k) => {
  const lang = localStorage.getItem(STORAGE_KEY) || 'ms';
  return DICT[lang]?.[k] ?? k;
}};
})();