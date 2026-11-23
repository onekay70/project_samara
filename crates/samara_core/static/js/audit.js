/* =====================================================================
   PROJECT SAMARA :: Audit & Mail Logs Viewer
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);

// ---- Elemen ----
const aPageInfo = $('a-page-info');
const aPageBtns = $('a-page-btns');
const mPageInfo = $('m-page-info');   // ⭐ nyah-comment
const mPageBtns = $('m-page-btns');   // ⭐ nyah-comment

// ---- State ----
const state = {
  audit: { page: 1, per_page: 5, q: '', module: '', action: '', loaded: false, abort: null },
  mail:  { page: 1, per_page: 5, q: '', status: '', loaded: false, abort: null },
};

// ---- Utiliti ----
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

async function jfetch(url, opts = {}) {
  const r = await fetch(url, { credentials: 'same-origin', ...opts });
  const ct = r.headers.get('content-type') || '';
  const data = ct.includes('json') ? await r.json().catch(() => null) : null;
  return { ok: r.ok, status: r.status, data };
}

// =====================================================================
//  TABS
// =====================================================================
document.querySelectorAll('.tab').forEach(t => {
  t.addEventListener('click', () => {
    document.querySelectorAll('.tab').forEach(x => x.classList.remove('active'));
    t.classList.add('active');
    const key = t.dataset.tab;
    $('panel-audit').style.display = key === 'audit' ? '' : 'none';
    $('panel-mail').style.display  = key === 'mail'  ? '' : 'none';
    if (key === 'audit' && !state.audit.loaded) muatAudit();
    if (key === 'mail'  && !state.mail.loaded)  muatMail();
  });
});

// =====================================================================
//  AUDIT TRAIL
// =====================================================================
async function muatAudit() {
  // Abort request sebelumnya (khusus audit)
  if (state.audit.abort) state.audit.abort.abort();
  state.audit.abort = new AbortController();

  const s = state.audit;
  const body = $('audit-body');
  body.innerHTML = `<tr><td colspan="6"><div class="empty">Memuatkan...</div></td></tr>`;

  const p = new URLSearchParams({
    page: s.page, per_page: s.per_page,
    q: s.q, module: s.module, action: s.action,
  });

  try {
    const { ok, status, data } = await jfetch('/api/admin/audit?' + p, {
      signal: state.audit.abort.signal,
    });
    if (status === 401) { location.href = '/login'; return; }
    if (!ok || !data) {
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat memuat.</div></td></tr>`;
      return;
    }

    s.loaded = true;
    const rows = data.data || [];
    if (!rows.length) {
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Tiada rekod.</div></td></tr>`;
    } else {
      body.innerHTML = rows.map(r => `
        <tr>
          <td class="col-nowrap">${fmtDate(r.created_at)}</td>
          <td><span class="tag tag-logout">${esc(r.module)}</span></td>
          <td><span class="tag tag-${esc((r.action || '').toLowerCase())}">${esc(r.action)}</span></td>
          <td>${esc(r.user_emel || '—')}</td>
          <td>${esc(r.detail || r.entity || '—')}</td>
          <td class="col-nowrap"><span class="ip-mono">${esc(r.ip_address || '—')}</span></td>
        </tr>
      `).join('');
    }

    samaraPager.render({
      infoEl: aPageInfo,
      btnsEl: aPageBtns,
      page:        data.page,
      total:       data.total,
      per_page:    data.per_page,
      total_pages: data.total_pages,
      onPage: (p) => {
        state.audit.page = p;
        muatAudit();
        window.scrollTo({ top: 0, behavior: 'smooth' });
      },
      onPerPage: (n) => {
        state.audit.per_page = n;
        state.audit.page     = 1;
        muatAudit();
      },
    });
  } catch (e) {
    if (e.name === 'AbortError') return;
    console.error('[audit]', e);
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat rangkaian.</div></td></tr>`;
  }
}

// =====================================================================
//  MAIL LOGS
// =====================================================================
async function muatMail() {
  // Abort request sebelumnya (khusus mail)
  if (state.mail.abort) state.mail.abort.abort();
  state.mail.abort = new AbortController();

  const s = state.mail;
  const body = $('mail-body');
  body.innerHTML = `<tr><td colspan="5"><div class="empty">Memuatkan...</div></td></tr>`;

  const p = new URLSearchParams({
    page: s.page, per_page: s.per_page,
    q: s.q, status: s.status,
  });

  try {
    const { ok, status, data } = await jfetch('/api/admin/mail-logs?' + p, {
      signal: state.mail.abort.signal,
    });
    if (status === 401) { location.href = '/login'; return; }
    if (!ok || !data) {
      body.innerHTML = `<tr><td colspan="5"><div class="empty">Ralat memuat.</div></td></tr>`;
      return;
    }

    s.loaded = true;
    const rows = data.data || [];
    if (!rows.length) {
      body.innerHTML = `<tr><td colspan="5"><div class="empty">Tiada rekod.</div></td></tr>`;
    } else {
      body.innerHTML = rows.map(r => {
        const cls = r.status === 'SUCCESS' ? 'tag-create'
                  : r.status === 'FAILED'  ? 'tag-delete'
                  : 'tag-logout';
        return `
          <tr>
            <td class="col-nowrap">${fmtDate(r.created_at)}</td>
            <td>${esc(r.recipient)}</td>
            <td>${esc(r.subject)}</td>
            <td><span class="tag ${cls}">${esc(r.status)}</span></td>
            <td class="col-nowrap">${fmtDate(r.sent_at)}</td>
          </tr>
        `;
      }).join('');
    }

    // ⭐ Guna mPageInfo + mPageBtns + state.mail + muatMail
    samaraPager.render({
      infoEl: mPageInfo,
      btnsEl: mPageBtns,
      page:        data.page,
      total:       data.total,
      per_page:    data.per_page,
      total_pages: data.total_pages,
      onPage: (pg) => {
        state.mail.page = pg;
        muatMail();
        window.scrollTo({ top: 0, behavior: 'smooth' });
      },
      onPerPage: (n) => {
        state.mail.per_page = n;
        state.mail.page     = 1;
        muatMail();
      },
    });
  } catch (e) {
    if (e.name === 'AbortError') return;
    console.error('[mail]', e);
    body.innerHTML = `<tr><td colspan="5"><div class="empty">Ralat rangkaian.</div></td></tr>`;
  }
}

// =====================================================================
//  FILTER EVENTS
// =====================================================================
let t1, t2;
$('audit-q')?.addEventListener('input', (e) => {
  clearTimeout(t1);
  t1 = setTimeout(() => {
    state.audit.q = e.target.value.trim();
    state.audit.page = 1;
    muatAudit();
  }, 350);
});
$('audit-module')?.addEventListener('change', (e) => {
  state.audit.module = e.target.value;
  state.audit.page = 1;
  muatAudit();
});
$('audit-action')?.addEventListener('change', (e) => {
  state.audit.action = e.target.value;
  state.audit.page = 1;
  muatAudit();
});
$('mail-q')?.addEventListener('input', (e) => {
  clearTimeout(t2);
  t2 = setTimeout(() => {
    state.mail.q = e.target.value.trim();
    state.mail.page = 1;
    muatMail();
  }, 350);
});
$('mail-status')?.addEventListener('change', (e) => {
  state.mail.status = e.target.value;
  state.mail.page = 1;
  muatMail();
});

// =====================================================================
//  INIT
// =====================================================================
(async () => {
  const { ok } = await jfetch('/api/auth/me');
  if (!ok) { location.href = '/login'; return; }
  muatAudit();
})();
})();