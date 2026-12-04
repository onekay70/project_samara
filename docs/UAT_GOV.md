# UAT Gov Gate — SAMARA (Fasa K)

Panduan ringkas untuk Super Admin / Pegawai sebelum promote staging jabatan.  
**Sesi praktikal (urutan + masa):** [`UAT_STAGING_RUN.md`](UAT_STAGING_RUN.md).

## Pra-syarat

1. Boot app: log `Migrasi selesai`, `/health` dan `/health/ready` OK.
2. Super Admin: tetapkan `/admin/letterhead` (org, jabatan, prefix).
3. HTTPS staging (jika ada): ikut senarai **Smoke HTTPS** dalam [`RELEASE.md`](RELEASE.md) (`ALLOWED_ORIGIN`, `SESSION_SECURE`, cookie `Secure`, HSTS).

## Senario 1 — Modul dengan SoD (cadangan: preset Permohonan)

1. Super Admin → `/admin/module-wizard` → preset **Permohonan** → Cipta terus (atau Isi borang + SoD).
2. Semak checklist: `{kod}.lihat` + `{kod}.urus` OK. Item `{kod}.lulus` bersifat **nasihat** — wizard **tidak** memberi `.lulus` automatik.
3. Berikan `{kod}.lulus` kepada peranan pelulus (cth. via data peranan / Super Admin) — **bukan** kepada semua penulis.
4. **Pegawai A** (ada `.urus`, tiada `.lulus`) cipta rekod → status awal `BARU` (cipta dengan `DILULUSKAN` dipaksa ke awal).
5. Pegawai A cuba `→ DILULUSKAN` → **403** (tiada `.lulus`). Transisi `→ DISEMAK` masih OK.
6. Selepas `.lulus` diberi kepada peranan pelulus: Pegawai A (pencipta) cuba lulus → **ditolak SoD**.
7. **Pegawai B** (akaun berbeza, ada `.lulus`) kemaskini ke `DILULUSKAN` → **OK**.
8. Buka `/registry/{kod}/surat/{id}`: No. Fail, **Klasifikasi: TERHAD**, **Tempoh simpan: 7 tahun**.

### Matriks ringkas

| Pelaku | Kebenaran | Tindakan | Dijangka |
|---|---|---|---|
| Penulis | `.urus` | cipta / DISEMAK | OK |
| Penulis | `.urus` sahaja | → DILULUSKAN | 403 |
| Pencipta | `.urus` + `.lulus`, SoD on | → DILULUSKAN | 400 SoD |
| Pelulus lain | `.urus` + `.lulus` | → DILULUSKAN | OK |
| Sesiapa | `.urus` mengganti `.lulus`? | — | **Tidak** |

## Senario 2 — Lampiran & a11y

1. Muat naik PDF sah pada medan file → pautan muat turun berfungsi (perlu login).
2. Fail palsu (nama `.pdf` tetapi isi teks) → ditolak.
3. Tab ke “Langkau ke kandungan” (pautan pertama pada wizard/CRUD); buka modal → fokus medan pertama; Tab berputar dalam dialog; klik backdrop / `Esc` tutup; fokus kembali ke butang pembuka.

## Senario 3 — Penahanan + dual-control

1. `/admin/audit` → Penahanan automatik: tetapkan hari ≥30, simpan, “Jalankan sekarang”.
2. Manual purge: `confirm: PURGE`. Jika `DUAL_CONTROL=true` (lalai bila `SESSION_SECURE`) → respons `pending_dual` (belum padam).
3. Super **lain** → UI `/admin/dual-control` (Lulus) atau `POST /api/admin/dual-control/:id/approve` → executed; pemohon sendiri → 400.
4. Senarai: `GET /api/admin/dual-control` / halaman Dual-Control. Dev: `DUAL_CONTROL=false` untuk bypass.

## Senario 6 — Fasa N (skop jabatan)

1. Tetapkan `jabatan` berbeza pada dua Pegawai (cth. Unit A / Unit B) melalui `/admin/pengguna`.
2. Setiap orang cipta rekod → senarai/CSV/get/patch/delete hanya nampak unit sendiri (silang unit → 404).
3. Pegawai tanpa jabatan → hanya rekod sendiri.
4. Super Admin nampak semua.
5. **SSO off:** tanpa env OIDC, `/login` tiada butang SSO; `/auth/oidc/start` → 404.

## Senario 8 — Fasa P (retensi + jabatan UI)

1. Modul dengan `retention_years`: senarai papar lajur Jabatan; Super boleh penapis jabatan.
2. Rekod melebihi tempoh → lencana **Layak lupus**; penapis “Layak lupus sahaja” / `?lupus=1`.
3. Super: **Retensi…** → dry-run → `confirm:LUPUS` (dual-control sama seperti purge jika aktif); Pegawai → 403 pada `/retention`.
4. `allow_delete=false` kekal halang butang Padam; lupus retensi Super masih dibenarkan selepas tempoh (selepas approve dual jika aktif).

## Senario 9 — Fasa Q (skop jabatan modul domain + staging)

1. Pastikan master jabatan: `GET /api/jabatan` ada Unit A / Unit B (atau seed `scripts/seed-staging.sql`).
2. Dua Pegawai: Unit A vs Unit B (`/admin/pengguna` dropdown).
3. Setiap pegawai cipta aset inventori + aduan (sebagai pengurus).
4. Pegawai A **tidak** nampak aset/aduan Unit B (list total); Super nampak semua.
5. Dokumen AWAM+AKTIF masih nampak merentas unit; DALAMAN ikut skop.
6. `/admin/letterhead`: simpan override unit — surat rekod pencipta Unit X guna prefix/kop unit.
7. Dokumen: muat naik PDF sebenar (bukan URL sahaja) → pautan `/api/dokumen/fail/…` berfungsi selepas login.
8. Ikut `docs/STAGING.md` smoke order sebelum promote. Playwright: `e2e/tests/jabatan-scope.spec.ts` (env `E2E_PEGAWAI_A_*` / `E2E_PEGAWAI_B_*`).

## Senario 7 — Fasa O (OIDC SSO)

1. Tetapkan keempat-empat `OIDC_*` + redirect sepadan IdP staging; boot log “OIDC discovery”.
2. `/login` papar **Log masuk dengan SSO** → authorize IdP → callback → sesi `/api/auth/me` OK; audit `LOGIN` `via=OIDC`.
3. Akaun sedia ada (emel sama) dipaut `oidc_sub`; login SSO seterusnya guna sub.
4. Emel belum verified / state rosak → redirect `/login?ralat=…`.
5. Kosongkan env OIDC → tiada butang; start → 404.

## Senario 5 — Fasa M (bilingual / e-surat / a11y)

1. `/login` + registry/wizard/audit/pengguna: butang BM/EN → chrome bertukar (bukan sel jadual JS).
2. Skip-link pada Letterhead, Dashboard admin, Emel, MFA, Lookup.
3. Surat: **Kod sah** 16 hex; `GET /api/registry/{kod}/surat/{id}/verify?sig=…` → `valid:true`; sig palsu → `valid:false`.

## Senario 4 — Fasa L (ops)

1. Modul dengan **Larang padam** / preset Permohonan: DELETE → 403; tiada butang Padam.
2. `/admin/audit`: penapis tarikh + eksport CSV ada lajur `id`.
3. Skip-link pada Pengguna / Audit / Modul.
4. Staging: ikut drill backup + putar rahsia dalam `DEPLOY.md` dan Smoke HTTPS dalam `RELEASE.md`.

## Terima / Tolak

| Kriteria | Terima |
|---|---|
| `.lulus` wajib untuk kelulusan (bukan `.urus`) | Ya |
| SoD halang self-approve | Ya |
| Cipta tidak boleh bypass status lulus | Ya |
| `allow_delete=false` halang padam | Ya |
| Surat papar klasifikasi + retensi | Ya |
| Audit CSV tarikh + `id` | Ya |
| BM/EN chrome rasmi (login/registry/audit) | Ya |
| Kod sah surat + verify API | Ya |
| Skop jabatan registry (unit / sendiri / super) | Ya |
| Skop jabatan modul domain (Fasa Q) | Ya |
| OIDC SSO opt-in (atau N/A jika dinyahaktif) | Ya / N/A |
| Retensi layak-lupus + penapis jabatan | Ya |
| Lampiran auth + magic-bytes | Ya |
| Skip-link / fokus / Esc | Ya |
| HTTPS staging (jika dalam skop) | Ya / N/A |

### Bukti automatik lokal (Bahagian B + DR/HTTPS)

Dilaksana 2026-12-05 — ringkas: [`evidence/GATE_LOCAL.md`](evidence/GATE_LOCAL.md).  
Smoke B + backup/restore-drill (`samara_drill`) + HTTPS lokal (`:3443`) **PASS**.  
Tandatangan manusia: **Hazwan**, 05/12/2026.  
HTTPS jabatan: `https://samara.trugate.net` — `https-evidence.ps1` **PASS** (2026-12-05). Deploy build terbaru masih disyorkan untuk paparan feature terkini, tapi smoke header HTTPS sudah lulus.

Tandatangan UAT: __Hazwan______ Tarikh: ___05/12/2026___
