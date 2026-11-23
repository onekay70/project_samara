/* =====================================================================
   PROJECT SAMARA :: Shared Pagination Helper
   Guna:
     samaraPager.render({
       infoEl:  $('page-info'),
       btnsEl:  $('page-btns'),
       page: 1, total: 100, per_page: 5, total_pages: 20,
       onPage: (p) => { ... },
       onPerPage: (n) => { ... },
     });
   ===================================================================== */
window.samaraPager = (() => {
'use strict';

const PER_PAGE_OPTIONS = [5, 10, 25, 50];
const DEFAULT_PER_PAGE = 5;
const MAX_PER_PAGE     = 50;

function pageRange(cur, total) {
  if (total <= 7) return Array.from({ length: total }, (_, i) => i + 1);
  if (cur <= 4)         return [1, 2, 3, 4, 5, '…', total];
  if (cur >= total - 3) return [1, '…', total-4, total-3, total-2, total-1, total];
  return [1, '…', cur-1, cur, cur+1, '…', total];
}

/**
 * Render pagination lengkap.
 * - infoEl : container untuk teks "Menunjukkan X–Y dari Z" + per-page selector
 * - btnsEl : container untuk butang halaman
 */
function render(opts) {
  const {
    infoEl, btnsEl,
    page, total, per_page, total_pages,
    onPage, onPerPage,
  } = opts;

  const totalPg = Math.max(total_pages || 1, 1);
  const cur     = Math.min(Math.max(page || 1, 1), totalPg);
  const mula    = total === 0 ? 0 : (page - 1) * per_page + 1;
  const akhir   = Math.min(page * per_page, total);

  // ---- Info + per-page selector ----
  if (infoEl) {
    infoEl.innerHTML = `
      <div class="pagination-text">
        Menunjukkan <b>${mula}</b>–<b>${akhir}</b> daripada <b>${total}</b>
      </div>
      <div class="pagination-perpage">
        Papar
        <select class="per-page-select" aria-label="Bilangan rekod per halaman">
          ${PER_PAGE_OPTIONS.map(n =>
            `<option value="${n}" ${n === per_page ? 'selected' : ''}>${n}</option>`
          ).join('')}
        </select>
        rekod
      </div>
    `;
    infoEl.querySelector('.per-page-select')?.addEventListener('change', (e) => {
      const v = parseInt(e.target.value, 10);
      if (Number.isFinite(v) && v >= 1 && v <= MAX_PER_PAGE) {
        onPerPage?.(v);
      }
    });
  }

  // ---- Butang halaman ----
  if (btnsEl) {
    let html = `<button ${cur <= 1 ? 'disabled' : ''} data-p="${cur - 1}" aria-label="Sebelum">‹</button>`;
    pageRange(cur, totalPg).forEach(p => {
      if (p === '…') html += `<button disabled>…</button>`;
      else html += `<button data-p="${p}" class="${p === cur ? 'active' : ''}">${p}</button>`;
    });
    html += `<button ${cur >= totalPg ? 'disabled' : ''} data-p="${cur + 1}" aria-label="Seterusnya">›</button>`;
    btnsEl.innerHTML = html;

    btnsEl.onclick = (e) => {
      const b = e.target.closest('button[data-p]');
      if (!b || b.disabled) return;
      const p = parseInt(b.dataset.p, 10);
      if (Number.isFinite(p) && p >= 1) onPage?.(p);
    };
  }
}

return { render, pageRange, PER_PAGE_OPTIONS, DEFAULT_PER_PAGE, MAX_PER_PAGE };
})();