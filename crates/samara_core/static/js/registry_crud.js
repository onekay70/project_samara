/* SAMARA :: Registry CRUD generik — /static/js/registry_crud.js */
(() => {
  'use strict';

  const kod = document.body?.dataset?.registryKod;
  if (!kod) return;

  const $ = (id) => document.getElementById(id);
  const body = $('reg-body');
  const head = $('reg-head');
  const modal = $('modal-reg');
  const form = $('form-reg');
  const alertEl = $('modal-alert');
  let page = 1;
  let perPage = 10;
  let editId = null;
  let fields = [];
  let modalOpener = null;
  let allowDelete = true;
  let retentionYears = null;
  let isSuper = false;
  const rowCache = new Map();
  const lookupCache = new Map();

  function t(key, fallback) {
    try {
      if (window.samaraI18n && typeof window.samaraI18n.t === 'function') {
        const v = window.samaraI18n.t(key);
        if (v && v !== key) return v;
      }
    } catch (_) { /* ignore */ }
    return fallback;
  }

  function focusableIn(root) {
    if (!root) return [];
    return Array.from(root.querySelectorAll(
      'a[href], button:not([disabled]), input:not([disabled]):not([type=hidden]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
    )).filter((el) => !el.hidden && el.offsetParent !== null);
  }

  function esc(s) {
    return String(s ?? '').replace(/[&<>"']/g, (c) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }

  function toast(msg, ok) {
    const a = $('toast-area');
    if (!a) return alert(msg);
    const t = document.createElement('div');
    t.className = 'toast ' + (ok ? 'toast-ok' : 'toast-err');
    t.textContent = msg;
    a.appendChild(t);
    setTimeout(() => t.remove(), 3000);
  }

  function lookupUrl(f, parentVal) {
    const src = f.lookup || 'negeri';
    if (src === 'negeri') return '/api/lookup/negeri';
    if (src === 'bandar') {
      if (!parentVal) return null;
      return '/api/lookup/bandar/' + encodeURIComponent(parentVal);
    }
    if (src === 'daerah') {
      if (!parentVal) return null;
      return '/api/lookup/daerah/' + encodeURIComponent(parentVal);
    }
    if (src === 'mukim') {
      if (!parentVal) return null;
      return '/api/lookup/mukim/' + encodeURIComponent(parentVal);
    }
    return null;
  }

  async function loadLookupOptions(el, f, parentVal, selected) {
    const url = lookupUrl(f, parentVal);
    el.innerHTML = '';
    const ph = document.createElement('option');
    ph.value = '';
    ph.textContent = url ? '— pilih —' : '— pilih induk dulu —';
    el.appendChild(ph);
    if (!url) return;
    const cacheKey = url;
    let rows = lookupCache.get(cacheKey);
    if (!rows) {
      const r = await fetch(url, { credentials: 'same-origin' });
      rows = r.ok ? await r.json() : [];
      lookupCache.set(cacheKey, rows || []);
      rows = lookupCache.get(cacheKey);
    }
    (rows || []).forEach((row) => {
      const opt = document.createElement('option');
      opt.value = row.kod;
      opt.textContent = `${row.nama} (${row.kod})`;
      el.appendChild(opt);
    });
    if (selected != null && selected !== '') el.value = String(selected);
  }

  function fieldLabel(f) {
    return (f.label && String(f.label).trim()) || f.name;
  }

  function fileDisplayName(stored) {
    if (!stored) return '';
    const i = String(stored).indexOf('_');
    return i >= 0 ? String(stored).slice(i + 1) : String(stored);
  }

  function fieldInput(f, value, row) {
    const wrap = document.createElement('div');
    wrap.className = 'field';
    const id = 'fld-' + f.name;
    const lab = document.createElement('label');
    lab.setAttribute('for', id);
    lab.textContent = fieldLabel(f) + (f.required ? ' *' : '');
    wrap.appendChild(lab);

    let el;
    if (f.type === 'boolean') {
      el = document.createElement('select');
      el.innerHTML = '<option value="true">Ya</option><option value="false">Tidak</option>';
      el.value = value === true || value === 'true' ? 'true' : 'false';
    } else if (f.type === 'select') {
      el = document.createElement('select');
      (f.options || []).forEach((o) => {
        const opt = document.createElement('option');
        opt.value = o;
        opt.textContent = o;
        el.appendChild(opt);
      });
      if (value != null) el.value = String(value);
    } else if (f.type === 'lookup') {
      el = document.createElement('select');
      el.dataset.lookup = f.lookup || 'negeri';
      if (f.lookup_parent) el.dataset.lookupParent = f.lookup_parent;
      const parentVal = f.lookup_parent && row ? row[f.lookup_parent] : (
        f.lookup_parent ? form?.elements?.[f.lookup_parent]?.value : null
      );
      loadLookupOptions(el, f, parentVal, value);
    } else if (f.type === 'file') {
      const hidden = document.createElement('input');
      hidden.type = 'hidden';
      hidden.name = f.name;
      hidden.id = id;
      if (value) hidden.value = String(value);
      const file = document.createElement('input');
      file.type = 'file';
      file.id = id + '-pick';
      file.accept = '.pdf,.png,.jpg,.jpeg,.webp,.txt';
      file.setAttribute('aria-label', 'Pilih ' + fieldLabel(f));
      const hint = document.createElement('div');
      hint.className = 'hint';
      hint.id = id + '-hint';
      hint.style.marginTop = '6px';
      hint.setAttribute('aria-live', 'polite');
      if (value) {
        const a = document.createElement('a');
        a.href = '/api/registry/' + encodeURIComponent(kod) + '/fail/' + encodeURIComponent(value);
        a.target = '_blank';
        a.rel = 'noopener';
        a.textContent = fileDisplayName(value) || 'Muat turun';
        hint.appendChild(a);
      } else {
        hint.textContent = 'PDF/imej/txt · maks 5MB';
      }
      file.addEventListener('change', async () => {
        if (!file.files || !file.files[0]) return;
        const fd = new FormData();
        fd.append('field', f.name);
        fd.append('file', file.files[0]);
        hint.textContent = 'Memuat naik…';
        const r = await fetch('/api/registry/' + encodeURIComponent(kod) + '/upload', {
          method: 'POST', credentials: 'same-origin', body: fd,
        });
        const j = await r.json().catch(() => ({}));
        if (!r.ok) {
          hint.textContent = j.ralat || 'Gagal muat naik';
          return;
        }
        hidden.value = j.value || '';
        hint.innerHTML = '';
        const a = document.createElement('a');
        a.href = j.url || '#';
        a.target = '_blank';
        a.rel = 'noopener';
        a.textContent = j.nama || 'Fail dimuat naik';
        hint.appendChild(a);
      });
      wrap.appendChild(hidden);
      wrap.appendChild(file);
      wrap.appendChild(hint);
      return wrap;
    } else if (f.type === 'textarea') {
      el = document.createElement('textarea');
      el.rows = 4;
      if (value != null) el.value = String(value);
    } else if (f.type === 'url') {
      el = document.createElement('input');
      el.type = 'url';
      el.placeholder = 'https://…';
      if (value != null) el.value = String(value);
    } else if (f.type === 'date') {
      el = document.createElement('input');
      el.type = 'date';
      if (value) el.value = String(value).slice(0, 10);
    } else if (f.type === 'integer' || f.type === 'decimal') {
      el = document.createElement('input');
      el.type = 'number';
      if (f.type === 'decimal') el.step = 'any';
      if (value != null && value !== '') el.value = value;
    } else {
      el = document.createElement('input');
      el.type = 'text';
      if (value != null) el.value = String(value);
    }
    el.name = f.name;
    el.id = id;
    el.required = !!f.required;
    if (f.required) el.setAttribute('aria-required', 'true');
    wrap.appendChild(el);
    return wrap;
  }

  function wireLookupParents() {
    fields.forEach((f) => {
      if (f.type !== 'lookup' || !f.lookup_parent) return;
      const child = form.elements[f.name];
      const parent = form.elements[f.lookup_parent];
      if (!child || !parent) return;
      parent.addEventListener('change', () => {
        loadLookupOptions(child, f, parent.value, '').then(() => {
          child.dispatchEvent(new Event('change'));
        });
      });
    });
  }

  function buildForm(row) {
    form.textContent = '';
    fields.forEach((f) => {
      form.appendChild(fieldInput(f, row ? row[f.name] : undefined, row));
    });
    wireLookupParents();
  }

  function openModal(row, opener) {
    modalOpener = opener || document.activeElement;
    editId = row?.id || null;
    const t = (k, fb) => (window.samaraI18n?.t?.(k) || fb);
    $('modal-title').textContent = editId ? t('reg.modal_edit', 'Kemaskini rekod') : t('reg.modal_new', 'Rekod baharu');
    $('modal-sub').textContent = kod;
    alertEl.className = 'alert';
    alertEl.textContent = '';
    buildForm(row);
    modal.hidden = false;
    modal.classList.add('show');
    const first = form.querySelector('input:not([type=hidden]), select, textarea');
    setTimeout(() => first?.focus(), 30);
  }

  function closeModal() {
    modal.classList.remove('show');
    modal.hidden = true;
    const back = modalOpener && document.contains(modalOpener)
      ? modalOpener
      : $('btn-baru');
    modalOpener = null;
    back?.focus();
  }

  function readForm() {
    const data = {};
    fields.forEach((f) => {
      const el = form.elements[f.name];
      if (!el) return;
      let v = el.value;
      if (f.type === 'boolean') data[f.name] = v === 'true';
      else if (f.type === 'integer') data[f.name] = v === '' ? null : Number(v);
      else if (f.type === 'decimal') data[f.name] = v === '' ? null : v;
      else if (v === '' && !f.required) data[f.name] = null;
      else data[f.name] = v;
    });
    return data;
  }

  function colCount() {
    return fields.length + 2; // jabatan + tindakan
  }

  function listQueryParams() {
    const q = new URLSearchParams({
      page: String(page),
      per_page: String(perPage),
      q: ($('cari')?.value || '').trim(),
    });
    if (isSuper) {
      const j = ($('penapis-jabatan')?.value || '').trim();
      if (j) q.set('jabatan', j);
    }
    if (retentionYears && $('penapis-lupus')?.checked) q.set('lupus', '1');
    return q;
  }

  function syncCsvHref() {
    const csv = $('btn-csv');
    if (!csv) return;
    const q = listQueryParams();
    q.delete('page');
    q.delete('per_page');
    const qs = q.toString();
    csv.href = '/api/registry/' + encodeURIComponent(kod) + '/export.csv' + (qs ? '?' + qs : '');
  }

  async function loadMeta() {
    const [rMeta, rMe] = await Promise.all([
      fetch('/api/registry/' + encodeURIComponent(kod) + '/meta', { credentials: 'same-origin' }),
      fetch('/api/auth/me', { credentials: 'same-origin' }),
    ]);
    if (!rMeta.ok) throw new Error('Gagal muat meta');
    const d = await rMeta.json();
    if (rMe.ok) {
      const me = await rMe.json();
      isSuper = Array.isArray(me.permissions) && me.permissions.includes('*');
    }
    fields = d.fields || [];
    $('reg-title').textContent = d.nama || kod;
    const g = d.governance;
    allowDelete = !(g && g.allow_delete === false);
    retentionYears = g && g.retention_years ? Number(g.retention_years) : null;
    const sub = $('reg-sub');
    if (sub) {
      if (g && (g.sod || g.allow_delete === false || g.classification || g.retention_years)) {
        const bits = [];
        if (g.sod) bits.push('SoD aktif');
        if (g.allow_delete === false) bits.push('larang padam');
        if (g.classification) bits.push(esc(g.classification));
        if (g.retention_years) bits.push('simpan ' + g.retention_years + ' thn');
        sub.textContent = 'Tadbir urus: ' + bits.join(' · ');
      }
    }
    head.innerHTML = fields.map((f) => `<th>${esc(fieldLabel(f))}</th>`).join('')
      + `<th>${esc(t('reg.jabatan', 'Jabatan'))}</th>`
      + '<th style="text-align:right">Tindakan</th>';
    const cetak = $('btn-cetak');
    if (cetak) cetak.href = '/registry/' + encodeURIComponent(kod) + '/cetak';
    if (isSuper && $('penapis-jabatan')) $('penapis-jabatan').style.display = '';
    if (retentionYears && $('wrap-lupus')) $('wrap-lupus').style.display = 'inline-flex';
    if (isSuper && retentionYears && $('btn-retensi')) $('btn-retensi').style.display = '';
    syncCsvHref();
  }

  async function load(p) {
    page = p || page;
    const q = listQueryParams();
    syncCsvHref();
    const r = await fetch('/api/registry/' + encodeURIComponent(kod) + '?' + q, {
      credentials: 'same-origin',
    });
    if (!r.ok) {
      body.innerHTML = `<tr><td colspan="${colCount()}"><div class="empty">Gagal memuat data.</div></td></tr>`;
      return;
    }
    const d = await r.json();
    $('jumlah').textContent = String(d.total ?? 0);
    if (window.samaraPager) {
      window.samaraPager.render({
        infoEl: $('page-info'),
        btnsEl: $('page-btns'),
        page: d.page,
        total: d.total,
        per_page: d.per_page,
        total_pages: d.total_pages,
        onPage: (n) => load(n),
        onPerPage: (n) => { perPage = n; load(1); },
      });
    }
    if (!d.data?.length) {
      body.innerHTML = `<tr><td colspan="${colCount()}"><div class="empty">Tiada rekod.</div></td></tr>`;
      return;
    }
    body.textContent = '';
    rowCache.clear();
    d.data.forEach((row) => {
      rowCache.set(row.id, row);
      const tr = document.createElement('tr');
      const cells = fields.map((f) => {
        let v = row[f.name];
        if (f.type === 'boolean') v = v ? 'Ya' : 'Tidak';
        if (f.type === 'file' && v) {
          const href = '/api/registry/' + encodeURIComponent(kod) + '/fail/' + encodeURIComponent(v);
          return `<td><a href="${esc(href)}" target="_blank" rel="noopener">${esc(fileDisplayName(v))}</a></td>`;
        }
        return `<td>${esc(v ?? '—')}</td>`;
      }).join('');
      const jab = row.created_by_jabatan || '—';
      const badge = row.layak_lupus
        ? ` <span class="muted" style="color:var(--danger,#b42318);font-weight:600;">[${esc(t('reg.lupus_badge', 'Layak lupus'))}]</span>`
        : '';
      const delBtn = allowDelete
        ? `<button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}" aria-label="Padam rekod">Padam</button>`
        : '';
      tr.innerHTML = cells
        + `<td>${esc(jab)}${badge}</td>`
        + `<td style="text-align:right">
            <a class="btn btn-sm btn-ghost" href="/registry/${encodeURIComponent(kod)}/surat/${esc(row.id)}" target="_blank" rel="noopener" aria-label="Surat rekod">Surat</a>
            <a class="btn btn-sm btn-ghost" href="/registry/${encodeURIComponent(kod)}/surat/${esc(row.id)}?print=1" target="_blank" rel="noopener" aria-label="Cetak PDF rekod">PDF</a>
            <button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}" aria-label="Edit rekod">Edit</button>
            ${delBtn}
          </td>`;
      body.appendChild(tr);
    });
  }

  $('btn-baru')?.addEventListener('click', (e) => openModal(null, e.currentTarget));
  $('btn-cari')?.addEventListener('click', () => load(1));
  $('cari')?.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.preventDefault(); load(1); }
  });
  $('penapis-jabatan')?.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.preventDefault(); load(1); }
  });
  $('penapis-lupus')?.addEventListener('change', () => load(1));
  $('btn-retensi')?.addEventListener('click', async () => {
    const prev = await fetch('/api/registry/' + encodeURIComponent(kod) + '/retention', {
      credentials: 'same-origin',
    });
    const pj = await prev.json().catch(() => ({}));
    if (!prev.ok) {
      toast(pj.ralat || 'Gagal pratonton retensi', false);
      return;
    }
    const n = pj.eligible ?? 0;
    if (!confirm(`Pratonton retensi: ${n} rekod layak lupus (simpan ${pj.retention_years} thn).\n\nOK = dry-run; batalkan jika tidak mahu teruskan.`)) {
      return;
    }
    const dry = await fetch('/api/registry/' + encodeURIComponent(kod) + '/retention', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ dry_run: true }),
    });
    const dj = await dry.json().catch(() => ({}));
    if (!dry.ok) {
      toast(dj.ralat || 'Dry-run gagal', false);
      return;
    }
    if (!dj.eligible) {
      toast('Tiada rekod layak lupus', true);
      return;
    }
    if (!confirm(`Dry-run: ${dj.eligible} rekod. Lupus (soft-delete) sekarang?\nTaip LUPUS akan dihantar.`)) {
      return;
    }
    const run = await fetch('/api/registry/' + encodeURIComponent(kod) + '/retention', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ dry_run: false, confirm: 'LUPUS' }),
    });
    const rj = await run.json().catch(() => ({}));
    if (!run.ok) {
      toast(rj.ralat || 'Lupus gagal', false);
      return;
    }
    if (rj.status === 'pending_dual') {
      toast('Menunggu dual-control — buka /admin/dual-control', true);
      return;
    }
    toast(`Dilupus: ${rj.purged ?? 0}`, true);
    load(1);
  });
  modal?.querySelectorAll('[data-close]').forEach((b) => b.addEventListener('click', closeModal));
  modal?.addEventListener('click', (e) => {
    if (e.target === modal) closeModal();
  });
  document.addEventListener('keydown', (e) => {
    if (!modal || modal.hidden) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      closeModal();
      return;
    }
    if (e.key !== 'Tab') return;
    const panel = modal.querySelector('.modal');
    const list = focusableIn(panel);
    if (!list.length) return;
    const first = list[0];
    const last = list[list.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  });
  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    const del = e.target.closest('[data-del]');
    if (edit) {
      const row = rowCache.get(edit.getAttribute('data-edit'));
      if (row) openModal(row, edit);
    }
    if (del) {
      const id = del.getAttribute('data-del');
      if (!confirm('Padam rekod ini?')) return;
      const r = await fetch('/api/registry/' + encodeURIComponent(kod) + '/' + encodeURIComponent(id), {
        method: 'DELETE',
        credentials: 'same-origin',
      });
      if (!r.ok) { toast('Gagal padam', false); return; }
      toast('Dipadam', true);
      load(page);
    }
  });
  $('btn-simpan')?.addEventListener('click', async () => {
    const data = readForm();
    const url = editId
      ? '/api/registry/' + encodeURIComponent(kod) + '/' + encodeURIComponent(editId)
      : '/api/registry/' + encodeURIComponent(kod);
    const r = await fetch(url, {
      method: editId ? 'PATCH' : 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(data),
    });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) {
      alertEl.className = 'alert alert-err';
      alertEl.setAttribute('role', 'alert');
      alertEl.textContent = j.ralat || 'Gagal simpan';
      return;
    }
    closeModal();
    toast('Disimpan', true);
    load(editId ? page : 1);
  });

  loadMeta().then(() => load(1)).catch((e) => {
    body.innerHTML = `<tr><td><div class="empty">${esc(e.message || e)}</div></td></tr>`;
  });
})();
