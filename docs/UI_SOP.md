# SOP UI — identiti SAMARA (+ idea layout luar)

Kita **kekal tema SAMARA** (`theme.css` / `style.css`, navy/emerald/dark, token `--glass*`).  
Rujukan luar (JobBox/Gable, Soft UI, glass dashboard) = **struktur kandungan & hierarki** sahaja — **bukan** salinan tema/warna/template.

**Skop:** glass + chrome + ikon seragam untuk **Super Admin, Pegawai, dan Pengguna Luaran** — semua skrin selepas login, bukan dashboard admin semata.

Tabler = idea spacing + ikon outline lokal (`#ti-*`), bukan CSS Tabler penuh.

## Prinsip

1. Identiti sendiri: warna, radius, glass, tipografi sistem.
2. Portal: aliran career-portal (hero → akses pantas → perkhidmatan → trust) dengan kandungan rasmi SAMARA.
3. Admin: Soft UI / glass — KPI row, panel 2 kol (modul + gambaran), sidebar kaca, paparan peranan tertapis.
4. Jangan import Bootstrap / Soft UI / JobBox CSS.
5. Ikon: `{{ICON_SPRITE}}` + `.si` + `icons.js`. Menu simpan `ti-…`.
6. Super Admin: lalai menu `SUPER_ADMIN`; dropdown “Paparan menu” untuk Pegawai / Luaran / Semua.

## Chrome admin (wajib)

```html
{{ADMIN_TOPCHROME}}
{{ADMIN_SCRIPTS}}
```

Sprite auto-inject jika tiada penanda. Chrome: toggle · tema · BM/EN · loceng · user.

## Kelas utama

| Kawasan | Kelas |
|--------|--------|
| Portal | `.portal-home`, `.portal-hero`, `.portal-cats`, `.portal-search`, `.portal-trust`, `.portal-card` |
| Dashboard | `.dash-shell`, `.dash-hero`, `.kpi-grid`, `.dash-main`, `.dash-panel`, `.dash-feed`, `.bento` |
| Auth | `.auth-wrap`, `.auth-card` |
| Admin penuh | `.admin-fluid`, `.form-rail` / `.settings-grid` (`auto-fit`), `.grid-2` |
| Tema switch | item guna `data-theme-pick` (bukan `data-theme`); token tema hanya pada `html[data-theme]` |

Profil dropdown: avatar initial + glass panel frosted (`--glass-popover` + blur), bukan tembus terus / ikon kosong.

Footer: `footer.foot` padat — portal boleh pautan/sosial + ©; app login-dalam © sahaja. Elak stats berganda & ruang kosong tinggi (body flex + layout-admin).

## Jangan

- Jangan ganti tema dengan purple Soft UI / JobBox.
- Jangan CDN ikon; jangan header admin tanpa bahasa/loceng.
- Jangan biarkan sidebar Super Admin dump semua peranan tanpa tapisan.

## Semakan PR

- [ ] Chrome admin + ikon `#ti-…`
- [ ] Glass merentas portal / auth / admin
- [ ] Portal: hero + cats + perkhidmatan + trust
- [ ] Dashboard: KPI + panel 2 kol
- [ ] Paparan peranan tidak bercampur (kecuali “Semua menu”)
