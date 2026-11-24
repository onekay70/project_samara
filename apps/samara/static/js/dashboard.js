/* Dashboard domain — poll /api/dashboard/ringkas */
(() => {
  'use strict';
  const $ = (id) => document.getElementById(id);

  function setAlert(d) {
    const box = $('dash-alert');
    const body = $('dash-alert-body');
    if (!box || !body) return;

    const lewat = Number(d.peminjaman?.lewat ?? 0);
    const baru = Number(d.aduan?.baru ?? 0);
    const bits = [];
    if (lewat > 0) {
      bits.push(`<strong>${lewat}</strong> pinjaman lewat pulang — <a href="/peminjaman">semak peminjaman</a>`);
    }
    if (baru > 0) {
      bits.push(`<strong>${baru}</strong> aduan baru — <a href="/aduan">semak aduan</a>`);
    }
    if (!bits.length) {
      box.classList.remove('show');
      body.innerHTML = '';
      return;
    }
    body.innerHTML = bits.join('<br>');
    box.classList.add('show');
  }

  async function load() {
    try {
      const r = await fetch('/api/dashboard/ringkas', { credentials: 'same-origin' });
      if (!r.ok) return;
      const d = await r.json();
      $('inv-jumlah').textContent = d.inventori?.jumlah ?? '—';
      $('inv-aktif').textContent = d.inventori?.aktif ?? '—';
      $('inv-pinjam').textContent = d.inventori?.dipinjam ?? '—';
      $('pj-aktif').textContent = d.peminjaman?.aktif ?? '—';
      if ($('pj-tempah')) $('pj-tempah').textContent = d.peminjaman?.tempahan ?? '—';
      $('pj-lewat').textContent = d.peminjaman?.lewat ?? '—';
      $('pj-pulang').textContent = d.peminjaman?.dipulangkan ?? '—';
      if ($('ad-baru')) $('ad-baru').textContent = d.aduan?.baru ?? '—';
      if ($('ad-proses')) $('ad-proses').textContent = d.aduan?.diproses ?? '—';
      if ($('sg-buka')) $('sg-buka').textContent = d.penyelenggaraan?.terbuka ?? '—';
      setAlert(d);
      if (d.dikemas_kini) {
        const t = new Date(d.dikemas_kini);
        $('dikemas').textContent = Number.isNaN(t.getTime())
          ? d.dikemas_kini
          : t.toLocaleString('ms-MY');
      }
    } catch (_) { /* biar senyap; cuba lagi pada poll seterusnya */ }
  }

  load();
  setInterval(load, 10_000);

  // Segar semula bila ada notifikasi SSE (jika disambung oleh notifications.js)
  window.addEventListener('samara:notif', () => load());
})();
