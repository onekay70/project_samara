/* =====================================================================
   PROJECT SAMARA :: Audit & Mail Logs Viewer
   ===================================================================== */
(() => {
'use strict';

const $ = (id) => document.getElementById(id);

const aPageInfo = $('a-page-info');
const aPageBtns = $('a-page-btns');
const mPageInfo = $('m-page-info');
const mPageBtns = $('m-page-btns');

const state = {
  audit: { page: 1, per_page: 10, q: '', module: '', action: '', from: '', to: '', loaded: false, abort: null },
  mail:  { page: 1, per_page: 10, q: '', status: '', loaded: false, abort: null },
};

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

function syncExportAudit() {
  const a = $('btn-export-audit');
  if (!a) return;
  const s = state.audit;
  const q = new URLSearchParams({
    q: s.q, module: s.module, action: s.action,
  });
  if (s.from) q.set('from', s.from);
  if (s.to) q.set('to', s.to);
  a.href = '/api/admin/audit/export.csv?' + q;
}

function syncExportMail() {
  const a = $('btn-export-mail');
  if (!a) return;
  const s = state.mail;
  const q = new URLSearchParams({ q: s.q, status: s.status });
  a.href = '/api/admin/mail-logs/export.csv?' + q;
}

async function muatRingkas() {
  const { ok, data } = await jfetch('/api/admin/audit/ringkas');
  if (!ok || !data) return;
  $('rk-audit').textContent = String(data.audit_24h ?? '—');
  $('rk-login').textContent = String(data.login_failed_24h ?? '—');
  $('rk-mail-fail').textContent = String(data.mail_failed_24h ?? '—');
  $('rk-mail-pend').textContent = String(data.mail_pending ?? '—');
  const fail = Number(data.mail_failed_24h || 0);
  if (fail > 0 && $('rk-mail-fail')) {
    $('rk-mail-fail').style.color = 'var(--danger, #dc2626)';
  }
}

document.querySelectorAll('[role="tab"][data-tab]').forEach(t => {
  t.addEventListener('click', () => activateTab(t, true));
  t.addEventListener('keydown', (e) => {
    const tabs = [...document.querySelectorAll('[role="tab"][data-tab]')];
    const idx = tabs.indexOf(t);
    let next = null;
    if (e.key === 'ArrowRight') next = tabs[(idx + 1) % tabs.length];
    if (e.key === 'ArrowLeft') next = tabs[(idx - 1 + tabs.length) % tabs.length];
    if (e.key === 'Home') next = tabs[0];
    if (e.key === 'End') next = tabs[tabs.length - 1];
    if (next) { e.preventDefault(); next.focus(); activateTab(next, true); }
  });
});

function activateTab(t, focusPanel) {
  document.querySelectorAll('[role="tab"][data-tab]').forEach(x => {
    const on = x === t;
    x.classList.toggle('active', on);
    x.setAttribute('aria-selected', on ? 'true' : 'false');
    x.tabIndex = on ? 0 : -1;
  });
  const key = t.dataset.tab;
  $('panel-audit').style.display = key === 'audit' ? '' : 'none';
  $('panel-mail').style.display  = key === 'mail'  ? '' : 'none';
  if (key === 'audit' && !state.audit.loaded) muatAudit();
  if (key === 'mail'  && !state.mail.loaded)  muatMail();
  if (focusPanel) $(key === 'audit' ? 'panel-audit' : 'panel-mail')?.focus({ preventScroll: true });
});

async function muatAudit() {
  if (state.audit.abort) state.audit.abort.abort();
  state.audit.abort = new AbortController();

  const s = state.audit;
  const body = $('audit-body');
  body.innerHTML = `<tr><td colspan="6"><div class="empty">Memuatkan...</div></td></tr>`;
  syncExportAudit();

  const p = new URLSearchParams({
    page: s.page, per_page: s.per_page,
    q: s.q, module: s.module, action: s.action,
  });
  if (s.from) p.set('from', s.from);
  if (s.to) p.set('to', s.to);

  try {
    const { ok, status, data } = await jfetch('/api/admin/audit?' + p, {
      signal: state.audit.abort.signal,
    });
    if (status === 401) { location.href = '/login'; return; }
    if (status === 403) {
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Tiada kebenaran audit.lihat.</div></td></tr>`;
      return;
    }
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
          <td title="${esc(r.entity || '')}">${esc(r.detail || r.entity || '—')}</td>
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

async function muatMail() {
  if (state.mail.abort) state.mail.abort.abort();
  state.mail.abort = new AbortController();

  const s = state.mail;
  const body = $('mail-body');
  body.innerHTML = `<tr><td colspan="6"><div class="empty">Memuatkan...</div></td></tr>`;
  syncExportMail();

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
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat memuat.</div></td></tr>`;
      return;
    }

    s.loaded = true;
    const rows = data.data || [];
    if (!rows.length) {
      body.innerHTML = `<tr><td colspan="6"><div class="empty">Tiada rekod.</div></td></tr>`;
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
            <td style="max-width:220px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;"
                title="${esc(r.error || '')}">${esc(r.error || '—')}</td>
            <td class="col-nowrap">${fmtDate(r.sent_at)}</td>
          </tr>
        `;
      }).join('');
    }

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
    body.innerHTML = `<tr><td colspan="6"><div class="empty">Ralat rangkaian.</div></td></tr>`;
  }
}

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
$('audit-from')?.addEventListener('change', (e) => {
  state.audit.from = e.target.value || '';
  state.audit.page = 1;
  muatAudit();
});
$('audit-to')?.addEventListener('change', (e) => {
  state.audit.to = e.target.value || '';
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

$('btn-purge')?.addEventListener('click', async () => {
  const days = Number($('purge-days')?.value || 90);
  const target = $('purge-target')?.value || 'both';
  if (!confirm(`Padam rekod lebih tua daripada ${days} hari (${target})? Tindakan ini tidak boleh dibatalkan.`)) {
    return;
  }
  const typed = window.prompt('Taip PURGE untuk sahkan penahanan:');
  if (typed !== 'PURGE') {
    $('purge-msg').textContent = 'Dibatalkan — sahkan dengan menaip PURGE.';
    return;
  }
  const msg = $('purge-msg');
  msg.textContent = 'Memproses…';
  const { ok, status, data } = await jfetch('/api/admin/audit/purge', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ days, target, confirm: 'PURGE' }),
  });
  if (status === 403) {
    msg.textContent = 'Super Admin sahaja.';
    return;
  }
  if (!ok) {
    msg.textContent = (data && data.ralat) || 'Gagal.';
    return;
  }
  if (data && data.status === 'pending_dual') {
    msg.innerHTML = `Menunggu dual-control (${esc(data.dual_id || '')}). <a href="/admin/dual-control">Buka panel</a>`;
    return;
  }
  msg.textContent = `Dipadam: audit ${data.audit_deleted}, mail ${data.mail_deleted}.`;
  muatRingkas();
  state.audit.loaded = false;
  state.mail.loaded = false;
  muatAudit();
});

async function muatRetention() {
  const { ok, data } = await jfetch('/api/admin/retention');
  if (!ok || !data) return;
  if ($('ret-enabled')) $('ret-enabled').checked = !!data.enabled;
  if ($('ret-audit-days')) $('ret-audit-days').value = data.audit_days ?? 365;
  if ($('ret-mail-days')) $('ret-mail-days').value = data.mail_days ?? 365;
  if ($('ret-msg') && data.last_run_at) {
    $('ret-msg').textContent = 'Terakhir: ' + new Date(data.last_run_at).toLocaleString('ms-MY');
  }
}

$('btn-ret-save')?.addEventListener('click', async () => {
  const msg = $('ret-msg');
  msg.textContent = 'Menyimpan…';
  const { ok, data } = await jfetch('/api/admin/retention', {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      enabled: !!$('ret-enabled')?.checked,
      audit_days: Number($('ret-audit-days')?.value || 365),
      mail_days: Number($('ret-mail-days')?.value || 365),
    }),
  });
  msg.textContent = ok ? 'Polisi disimpan.' : ((data && data.ralat) || 'Gagal.');
});

$('btn-ret-run')?.addEventListener('click', async () => {
  if (!confirm('Jalankan penahanan mengikut polisi sekarang?')) return;
  const msg = $('ret-msg');
  msg.textContent = 'Menjalankan…';
  const { ok, data } = await jfetch('/api/admin/retention/run', { method: 'POST' });
  if (!ok) {
    msg.textContent = (data && data.ralat) || 'Gagal.';
    return;
  }
  if (data && data.status === 'pending_dual') {
    msg.innerHTML = `Menunggu dual-control. <a href="/admin/dual-control">Buka panel</a>`;
    return;
  }
  const r = data.result || {};
  msg.textContent = `Selesai: audit ${r.audit_deleted ?? 0}, mail ${r.mail_deleted ?? 0}.`;
  muatRingkas();
});

(async () => {
  const { ok } = await jfetch('/api/auth/me');
  if (!ok) { location.href = '/login'; return; }
  syncExportAudit();
  syncExportMail();
  muatRingkas();
  muatAudit();
  muatRetention();
})();
})();
