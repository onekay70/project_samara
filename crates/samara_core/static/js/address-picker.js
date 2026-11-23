/* =====================================================================
   Pemilih alamat: Negeri > Bandar (dropdown) + Poskod (medan teks, data PROMIS)
   Guna API awam /api/lookup/*. Semua nilai dimasukkan melalui textContent
   / .value (bukan innerHTML), jadi selamat daripada XSS.

   Poskod ialah medan teks 5 digit dengan cadangan (datalist) daripada poskod
   yang sedia ada di bawah bandar terpilih. Jika poskod belum ada, pengguna
   boleh menaipnya sendiri; pelayan akan mencipta rekod poskod di bawah bandar.

   Guna:
     const addr = samaraAddress.mount(document.getElementById('alamat-box'));
     await addr.set({ alamat, negeri_kod, bandar_kod, poskod });
     const payload = { ...addr.get() };   // nilai kosong = null
   ===================================================================== */
(function () {
  const LEVELS = [
    { key: 'negeri_kod', label: 'Negeri', url: () => '/api/lookup/negeri',
      text: (i) => i.nama },
    { key: 'bandar_kod', label: 'Bandar', url: (p) => '/api/lookup/bandar/' + encodeURIComponent(p),
      text: (i) => i.nama },
  ];
  const POSKOD_URL = (bandar) => '/api/lookup/poskod/' + encodeURIComponent(bandar);
  let seq = 0;

  async function fetchList(url) {
    try {
      const r = await fetch(url, { credentials: 'same-origin' });
      return r.ok ? await r.json() : [];
    } catch { return []; }
  }

  function el(tag, attrs = {}, children = []) {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (k === 'class') e.className = v; else e.setAttribute(k, v);
    }
    children.forEach((c) => e.appendChild(c));
    return e;
  }

  function mount(container) {
    container.textContent = '';

    const ta = el('textarea', { name: 'alamat', rows: '2', maxlength: '300',
                                placeholder: 'No. unit, jalan, taman / kawasan' });
    const taLab = el('label'); taLab.textContent = 'Alamat';
    container.appendChild(el('div', { class: 'field' }, [taLab, ta]));

    const selects = {};
    const row = el('div', { class: 'grid-2' });
    LEVELS.forEach((lv) => {
      const sel = el('select', { name: lv.key });
      const lab = el('label'); lab.textContent = lv.label;
      row.appendChild(el('div', { class: 'field' }, [lab, sel]));
      selects[lv.key] = sel;
    });

    // Poskod: medan teks + cadangan
    const listId = 'poskod-list-' + (++seq);
    const pos = el('input', { name: 'poskod', type: 'text', inputmode: 'numeric',
                              maxlength: '5', pattern: '[0-9]{5}', autocomplete: 'off',
                              list: listId, placeholder: 'cth. 41000' });
    const dl = el('datalist', { id: listId });
    const posLab = el('label'); posLab.textContent = 'Poskod';
    const hint = el('small', { class: 'hint', style: 'color:#6b6b6b;font-size:12px;display:block;margin-top:4px' });
    hint.textContent = 'Taip poskod anda. Jika tiada dalam cadangan, ia akan ditambah.';
    row.appendChild(el('div', { class: 'field' }, [posLab, pos, dl, hint]));
    container.appendChild(row);

    pos.addEventListener('input', () => {
      const d = pos.value.replace(/\D/g, '').slice(0, 5);
      if (d !== pos.value) pos.value = d;
    });

    // Isi cadangan poskod untuk bandar terpilih (kosong jika tiada bandar).
    async function fillPoskod(bandar) {
      dl.textContent = '';
      pos.disabled = !bandar;
      if (!bandar) { pos.value = ''; return; }
      const items = await fetchList(POSKOD_URL(bandar));
      items.forEach((i) => dl.appendChild(el('option', { value: i.poskod })));
    }

    // Isi satu select; pulangkan bilangan pilihan sebenar.
    async function fill(idx, parentVal) {
      const lv = LEVELS[idx], sel = selects[lv.key];
      sel.textContent = '';
      const ph = el('option', { value: '' });
      ph.textContent = '— Pilih ' + lv.label + ' —';
      sel.appendChild(ph);
      sel.disabled = true;
      if (idx > 0 && !parentVal) return 0;

      const items = await fetchList(lv.url(parentVal));
      items.forEach((i) => {
        const o = el('option', { value: i.kod });
        o.textContent = lv.text(i);
        sel.appendChild(o);
      });
      if (items.length === 0) ph.textContent = '— Tiada data —';
      sel.disabled = items.length === 0;
      return items.length;
    }

    selects.negeri_kod.addEventListener('change', async () => {
      const v = selects.negeri_kod.value;
      await fillPoskod(null);
      await fill(1, v || null);
    });
    selects.bandar_kod.addEventListener('change', async () => {
      pos.value = '';
      await fillPoskod(selects.bandar_kod.value || null);
    });

    fill(0, null);
    fill(1, null);
    fillPoskod(null);

    return {
      get() {
        return {
          alamat:     ta.value.trim() || null,
          negeri_kod: selects.negeri_kod.value || null,
          bandar_kod: selects.bandar_kod.value || null,
          poskod:     pos.value.trim() || null,
        };
      },
      async set(v = {}) {
        ta.value = v.alamat || '';
        const has = (key, val) => val && [...selects[key].options].some((o) => o.value === val);

        await fill(0, null);
        if (!has('negeri_kod', v.negeri_kod)) { await fill(1, null); await fillPoskod(null); return; }
        selects.negeri_kod.value = v.negeri_kod;

        await fill(1, v.negeri_kod);
        if (!has('bandar_kod', v.bandar_kod)) { await fillPoskod(null); return; }
        selects.bandar_kod.value = v.bandar_kod;

        await fillPoskod(v.bandar_kod);
        pos.value = v.poskod || '';
      },
      clear() { return this.set({}); },
    };
  }

  window.samaraAddress = { mount };
})();
