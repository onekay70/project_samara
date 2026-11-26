# Kit modul domain SAMARA

Template **CRUD + carian** siap shell enjin (topbar BM/notif/roles, sidebar, pagination, audit, kebenaran).

Placeholder: `modul_x` / `Modul X`. Ganti semua dengan nama modul anda.

## Cara pantas (CLI)

```bash
cargo run -p samara_cli -- module add nama_modul --app samara
# pilihan: --icon 🏫  --sort 230
```

CLI salin kit, rename, dan wire `lib.rs` / `main.rs` automatik.

## 1. Salin fail (manual)

Dari root workspace, contoh modul `sekolah` dalam produk `apps/samara`:

| Dari kit | Ke |
|---|---|
| `modul_x.rs` | `apps/samara/src/sekolah.rs` |
| `modul_x.html` | `apps/samara/templates/sekolah.html` |
| `modul_x.js` | `apps/samara/static/js/sekolah.js` |
| `20250101999999_modul_x.sql` | `apps/samara/migrations/20250102000001_sekolah.sql` |

> Tukar timestamp migrasi supaya **selepas** migrasi sedia ada (unik, tertib menaik).

## 2. Find & replace (dalam 4 fail yang disalin)

| Cari | Ganti (contoh) |
|---|---|
| `modul_x` | `sekolah` |
| `Modul X` | `Sekolah` |
| `MODUL_X` | `SEKOLAH` |

Semak juga path JS dalam HTML: `/app-static/js/sekolah.js`.

## 3. Wire (wajib — 3 tempat)

### `apps/samara/src/lib.rs`

```rust
pub mod sekolah;
```

### `apps/samara/src/main.rs` — daftar modul

```rust
ModuleSpec {
    kod: sekolah::KOD,
    nama: "Sekolah",
    keterangan: "Pengurusan sekolah (CRUD + carian)",
    sort_order: 230,
    menu_title: Some("Sekolah"),
    menu_url: Some("/sekolah"),
    menu_icon: Some("🏫"),
    menu_group: Some("aset"), // atau None; kumpulan di `sync_menu_groups`
    roles: &["PEGAWAI"], // domain = pegawai/awam; jangan ikat SUPER_ADMIN
},
```

(tambah dalam array `modules::register`; pastikan kumpulan wujud melalui `sync_menu_groups`)

### `apps/samara/src/main.rs` — merge router

```rust
let extra = inventori::router()
    .merge(peminjaman::router())
    .merge(sekolah::router());
```

## 4. Kebenaran (opsyen)

Migrasi kit tambah `modul_x.lihat` / `modul_x.urus` kepada `PEGAWAI`.  
Selepas rename, pastikan string kebenaran dalam `.sql` dan `perms` dalam `.rs` sepadan.

## 5. Run

```bash
cargo run -p samara
```

Log masuk → sidebar **Modul X** (atau nama baharu) → `/admin/modules` untuk toggle.

## Isi standard dalam kit

- Gate `modules::ensure_enabled`
- Kebenaran `*.lihat` / `*.urus`
- Audit CREATE / UPDATE / DELETE
- Halaman bertema enjin + topbar lengkap
- API list (page/carian/status) + get + create + update + delete
- Jadual contoh `modul_x_rekod` (kod, nama, status, catatan)
