(() => {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const body = $('body-pages');
  const modal = $('modal-page');
  const form = $('form-page');
  let page = 1, perPage = 10, editId = null;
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

  function openModal(row) {
    editId = row?.id || null;
    $('mp-title').textContent = editId ? 'Kemaskini Halaman' : 'Halaman Baharu';
    $('mp-alert').className = 'alert';
    form.reset();
    if (row) {
      form.slug.value = row.slug || '';
      form.title.value = row.title || '';
      form.meta_description.value = row.meta_description || '';
      form.body.value = row.body || '';
      form.sort_order.value = row.sort_order ?? 0;
      form.is_published.checked = !!row.is_published;
      form.show_in_footer.checked = !!row.show_in_footer;
    }
    modal.classList.add('show');
  }

  async function load(p) {
    page = p || page;
    const q = new URLSearchParams({
      page: String(page), per_page: String(perPage),
      q: $('cari')?.value.trim() || '',
    });
    const r = await fetch('/api/admin/halaman?' + q, { credentials: 'same-origin' });
    if (!r.ok) {
      body.innerHTML = '<tr><td colspan="5"><div class="empty">Gagal memuat.</div></td></tr>';
      return;
    }
    const d = await r.json();
    $('jumlah').textContent = String(d.total ?? 0);
    if (window.samaraPager) {
      window.samaraPager.render({
        infoEl: $('page-info'), btnsEl: $('page-btns'),
        page: d.page, total: d.total, per_page: d.per_page,
        total_pages: d.total_pages, onPage: (n) => load(n),
        onPerPage: (n) => { perPage = n; load(1); },
      });
    }
    cache.clear();
    if (!d.data?.length) {
      body.innerHTML = '<tr><td colspan="5"><div class="empty">Tiada halaman.</div></td></tr>';
      return;
    }
    body.innerHTML = d.data.map((row) => {
      cache.set(row.id, row);
      return `<tr>
        <td><code>${esc(row.slug)}</code>
          ${row.is_published ? `<div class="meta"><a href="/halaman/${esc(row.slug)}" target="_blank">Buka</a></div>` : ''}
        </td>
        <td>${esc(row.title)}</td>
        <td>${row.is_published ? '● Published' : '○ Draf'}</td>
        <td>${row.show_in_footer ? 'Ya' : '—'}</td>
        <td style="text-align:right;">
          <button type="button" class="btn btn-sm btn-secondary" data-edit="${esc(row.id)}">Edit</button>
          <button type="button" class="btn btn-sm btn-danger" data-del="${esc(row.id)}">Padam</button>
        </td></tr>`;
    }).join('');
  }

  $('btn-tambah')?.addEventListener('click', () => openModal(null));
  modal?.querySelectorAll('[data-close]').forEach((b) =>
    b.addEventListener('click', () => modal.classList.remove('show')));

  $('btn-simpan')?.addEventListener('click', async () => {
    if (!form.reportValidity()) return;
    const payload = {
      slug: form.slug.value.trim(),
      title: form.title.value.trim(),
      meta_description: form.meta_description.value.trim() || null,
      body: form.body.value,
      sort_order: Number(form.sort_order.value) || 0,
      is_published: !!form.is_published.checked,
      show_in_footer: !!form.show_in_footer.checked,
    };
    const url = editId ? '/api/admin/halaman/' + editId : '/api/admin/halaman';
    const method = editId ? 'PATCH' : 'POST';
    const r = await fetch(url, {
      method, credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      $('mp-alert').className = 'alert show alert-error';
      $('mp-alert').textContent = d.ralat || 'Gagal menyimpan.';
      return;
    }
    modal.classList.remove('show');
    toast(editId ? 'Halaman dikemas kini.' : 'Halaman dicipta.', true);
    load(editId ? page : 1);
  });

  body?.addEventListener('click', async (e) => {
    const edit = e.target.closest('[data-edit]');
    if (edit) { openModal(cache.get(edit.getAttribute('data-edit'))); return; }
    const del = e.target.closest('[data-del]');
    if (!del || !confirm('Padam halaman ini?')) return;
    const r = await fetch('/api/admin/halaman/' + del.getAttribute('data-del'), {
      method: 'DELETE', credentials: 'same-origin',
    });
    if (!r.ok && r.status !== 204) { toast('Gagal memadam.', false); return; }
    toast('Halaman dipadam.', true);
    load(page);
  });

  let t;
  $('cari')?.addEventListener('input', () => {
    clearTimeout(t); t = setTimeout(() => load(1), 300);
  });
  load(1);
})();
