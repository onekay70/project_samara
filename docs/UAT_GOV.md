# UAT Gov Gate — SAMARA (Fasa K)

Panduan ringkas untuk Super Admin / Pegawai sebelum promote staging jabatan.

## Pra-syarat

1. Boot app: log `Migrasi selesai`, `/health` dan `/health/ready` OK.
2. Super Admin: tetapkan `/admin/letterhead` (org, jabatan, prefix).
3. HTTPS staging (jika ada): `ALLOWED_ORIGIN=https://…`, `SESSION_SECURE=true`, cookie `Secure`, HSTS.

## Senario 1 — Modul dengan SoD (cadangan: preset Permohonan)

1. Super Admin → `/admin/module-wizard` → preset **Permohonan** → Cipta terus (atau Isi borang).
2. Semak checklist: `{kod}.lihat`, `{kod}.urus`, `{kod}.lulus` wujud.
3. **Pegawai A** cipta rekod (status awal `BARU`).
4. Pegawai A cuba tukar status ke `DILULUSKAN` terus (jika transisi dibenarkan) → **ditolak SoD** (pencipta ≠ pelulus).
5. **Pegawai B** (akaun berbeza) kemaskini status `BARU → DISEMAK → DILULUSKAN` → **OK**.
6. Buka `/registry/{kod}/surat/{id}`: No. Fail, klasifikasi **TERHAD**, tempoh simpan 7 tahun.

## Senario 2 — Lampiran & a11y

1. Muat naik PDF sah pada medan file → pautan muat turun berfungsi (perlu login).
2. Fail palsu (nama `.pdf` tetapi isi teks) → ditolak.
3. Tab ke “Langkau ke kandungan”; buka modal → fokus pada medan pertama; `Esc` tutup modal.

## Senario 3 — Penahanan

1. `/admin/audit` → Penahanan automatik: tetapkan hari ≥30, simpan, “Jalankan sekarang”.
2. Manual purge masih perlukan `confirm: PURGE`.

## Terima / Tolak

| Kriteria | Terima |
|---|---|
| SoD halang self-approve | Ya |
| Surat papar klasifikasi + retensi | Ya |
| Lampiran auth + magic-bytes | Ya |
| Skip-link / fokus / Esc | Ya |
| HTTPS staging (jika dalam skop) | Ya / N/A |

Tandatangan UAT: _____________ Tarikh: _____________
