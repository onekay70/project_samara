(() => {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const formSet = $('form-settings');
  const formSoc = $('form-social');
  const body = $('body-social');
  const modal = $('modal-social');
  let editId = null;
  const cache = new Map();

  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) =>
    ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function toast(msg, ok) {
    const a = $('toast-area'); if (!a) return alert(msg);
    const t = document.createElement('div');
    t.className = 'toast ' + (ok ? 'toast-ok' : 'toast-err');
    t.textContent = msg; a.appendChild(t);
    setTimeout(() => t.remove(), 3000);
  }

  async function loadSettings() {
    const r = await fetch('/api/admin/portal-settings', { credentials: 'same-origin' });
    if (!r.ok) return;
    const d = await r.json();
    formSet.hero_title.value = d.hero_title || '';
    formSet.hero_sub.value = d.hero_sub || '';
    formSet.meta_description.value = d.meta_description || '';
    formSet.footer_text.value = d.footer_text || '';
    formSet.contact_email.value = d.contact_email || '';
    formSet.contact_phone.value = d.contact_phone || '';
    formSet.robots_extra.value = d.robots_extra || '';
  }

  formSet?.addEventListener('submit', async (e) => {
    e.preventDefault();
    const payload = {
      hero_title: formSet.hero_title.value.trim(),
      hero_sub: formSet.hero_sub.value.trim(),
      meta_description: formSet.meta_description.value.trim(),
      footer_text: formSet.footer_text.value.trim(),
      contact_email: formSet.contact_email.value.trim(),
      contact_phone: formSet.contact_phone.value.trim(),
      robots_extra: formSet.robots_extra.value,
    };
    const r = await fetch('/api/admin/portal-settings', {
      method: 'PATCH', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const d = await r.json().catch(() => ({}));
    const alert = $('set-alert');
    if (!r.ok) {
      alert.className = 'alert show alert-error';
      alert.textContent = d.ralat || 'Gagal menyimpan.';
      return;
    }
    alert.className = 'alert show alert-ok';
    alert.textContent = 'Tetapan disimpan.';
    toast('Tetapan portal dikemas kini.', true);
  });

  async function loadSocial() {
    const r = await fetch('/api/admin/portal-social', { credentials: 'same-origin' });
    if (!r.ok) {
      body.innerHTML = '<tr><td colspan="6"><div class="empty">Gagal memuat.</div></td></tr>';
      return;
    }
    const d = await r.json();
    cache.clear();
    if (!d.data?.length) {
      body.innerHTML = '<tr><td colspan="6"><div class="empty">Tiada pautan.</div></td></tr>';
      return;
    }
    body.innerHTML = d.data.map((row) => {
      cache.set(row.id, row);
      return `<tr>
        <td>${row.sort_order}</td>
        <td>${
          row.icon
            ? (window.samaraIcons
                ? window.samaraIcons.html(row.icon, { title: row.label, cls: 'si', wrapClass: '' })
                : esc(row.icon))
            : '—'
        }</td>
        <td>${esc(row.label)}</td>
        <td><code style="font-size:12px;">${esc(row.url)}</code></td>
        <td>${row.is_active ? '● Aktif' : '○ Nyahaktif'}</td>
        <td style="text-align:right;">
          <button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">Edit</button>
          <button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button>
        </td></tr>`;
    }).join('');
  }

  function openSocial(row) {
    editId = row?.id || null;
    $('ms-title').textContent = editId ? 'Kemaskini Pautan' : 'Pautan Baharu';
    $('ms-alert').className = 'alert';
    formSoc.reset();
    if (row) {
      formSoc.label.value = row.label || '';
      formSoc.url.value = row.url || '';
      formSoc.icon.value = row.icon || '🔗';
      formSoc.sort_order.value = row.sort_order ?? 0;
      formSoc.is_active.checked = !!row.is_active;
    } else {
      formSoc.icon.value = '🔗';
      formSoc.is_active.checked = true;
    }
    modal.classList.add('show');
  }

  $('btn-tambah-social')?.addEventListener('click', () => openSocial(null));
  modal?.querySelectorAll('[data-close]').forEach((b) =>
    b.addEventListener('click', () => modal.classList.remove('show')));

  $('btn-simpan-social')?.addEventListener('click', async () => {
    if (!formSoc.reportValidity()) return;
    const payload = {
      label: formSoc.label.value.trim(),
      url: formSoc.url.value.trim(),
      icon: formSoc.icon.value.trim() || '🔗',
      sort_order: Number(formSoc.sort_order.value) || 0,
      is_active: !!formSoc.is_active.checked,
    };
    const url = editId ? '/api/admin/portal-social/' + editId : '/api/admin/portal-social';
    const method = editId ? 'PATCH' : 'POST';
    const r = await fetch(url, {
      method, credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      $('ms-alert').className = 'alert show alert-error';
      $('ms-alert').textContent = d.ralat || 'Gagal.';
      return;
    }
    modal.classList.remove('show');
    toast(editId ? 'Pautan dikemas kini.' : 'Pautan ditambah.', true);
    loadSocial();
  });

  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    if (edit) { openSocial(cache.get(edit.getAttribute('data-edit'))); return; }
    const del = e.target.closest('[data-del]');
    if (!del || !confirm('Padam pautan ini?')) return;
    const r = await fetch('/api/admin/portal-social/' + del.getAttribute('data-del'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) { toast('Gagal memadam.', false); return; }
    toast('Pautan dipadam.', true);
    loadSocial();
  });

  loadSettings();
  loadSocial();
})();
