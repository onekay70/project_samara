# samara_core

Enjin asas SAMARA: autentikasi, sesi DB, CAPTCHA, RBAC, pengurusan pengguna, menu sistem, portal, audit, mailer, dan lookup alamat.

Aplikasi produk bergantung pada crate ini dan menambah modul domain melalui `Router::merge`.

## Bentuk workspace

```text
project_samara/
  crates/samara_core/   ← enjin (crate ini)
  apps/samara/          ← produk semasa
  apps/demo/            ← contoh nipis (1 modul domain) — lihat corak merge
  apps/<app_baharu>/    ← sistem seterusnya
```

Contoh nyata: `cargo run -p samara_demo` → http://127.0.0.1:3501 (bukan `BIND_ADDR` produk).
Log masuk di `/login`, kemudian `/demo/hello`. Port demo: `DEMO_BIND_ADDR` (lalai `:3501`).

## Cara buat sistem / modul baharu (salin Hello)

Jangan edit logik login/RBAC dalam `samara_core` kecuali feature enjin.
Modul domain hidup dalam `apps/…`. Template siap sedia: [`apps/demo`](../../apps/demo).

### Kit modul domain (CRUD lengkap — disyorkan untuk modul dalam app sedia ada)

**Automatik (disyorkan):**

```bash
cargo run -p samara_cli -- module add nama_modul --app samara
# pilihan: --icon 🏫  --sort 230
```

Salin kit [`_templates/modul_domain`](../../_templates/modul_domain), rename placeholder,
dan wire `lib.rs` / `main.rs` (register + merge router).

**Manual:** salin fail kit → find-replace `modul_x` → nama anda → wire 3 baris
(lihat README dalam folder kit).

### Langkah cepat (disyorkan)

0. **Atau jana automatik dengan CLI:**

```bash
cargo run -p samara_cli -- new nama_sistem
# pilihan: --module <kod>  --port <n>
# contoh: cargo run -p samara_cli -- new klinik --module pesakit --port 3520
cargo run -p nama_sistem
```

CLI mencipta `apps/<nama>/` (modul domain + `migrations/`), daftar ke workspace,
port sendiri (`NAMA_BIND_ADDR`), dan topbar standard (BM / notif / roles).

1. **Atau salin app contoh secara manual** (jika tak guna CLI):

```text
apps/demo/          →  apps/nama_sistem/
  src/main.rs
  src/hello.rs      →  src/inventori.rs   (contoh nama)
  Cargo.toml        →  tukar name = "nama_sistem"
```

Tambah `"apps/nama_sistem"` dalam `[workspace].members` di root `Cargo.toml`.

Modul domain sebenar dalam produk: lihat `apps/samara` → Inventori (`/inventori`).

2. **Edit modul** (`inventori.rs`, salinan daripada `hello.rs`):

| Apa | Contoh |
|---|---|
| `KOD` | `"inventori"` |
| Route halaman | `/inventori` |
| Route API | `/api/inventori/...` |
| HTML | kekalkan shell enjin (`theme.css`, topbar, sidebar); ubah kandungan `main` sahaja |
| Link kembali | `/portal/dashboard` (bukan `/portal`) |
| Gate | `modules::ensure_enabled(&s, KOD).await?` di setiap handler |

3. **Daftar dalam `main.rs`:**

```rust
mod inventori;

use samara_core::services::modules::{self, ModuleSpec};

let module_flags = modules::register(&db, &[ModuleSpec {
    kod: inventori::KOD,
    nama: "Inventori",
    keterangan: "Modul domain inventori",
    sort_order: 210,
    menu_title: Some("Inventori"),
    menu_url: Some("/inventori"),
    menu_icon: Some("📦"),
    roles: &["SUPER_ADMIN", "PEGAWAI"],
}]).await?;

// masukkan module_flags ke AppState.modules

let extra = inventori::router();
// beberapa modul: inventori::router().merge(laporan::router())
let app = build_app(state, &cfg, extra)?;
```

4. **Jalankan & uji**

```bash
cargo run -p nama_sistem
```

- Log masuk → sidebar nampak item menu modul.
- Super Admin: `/admin/modules` untuk aktif / nyahaktif (tanpa restart).
- Port demo: guna `DEMO_BIND_ADDR` (lalai `127.0.0.1:3501`), **bukan** `BIND_ADDR` produk.

### Nota UI

Halaman modul mesti muat CSS/JS enjin supaya theme ikut SAMARA:

- `/static/css/theme.css` + `/static/css/style.css`
- topbar + `<aside class="sidebar" id="sidebar">`
- skrip: `theme.js`, `user-menu.js`, `sidebar.js` (dan lain jika perlu)

Rujuk [`apps/demo/src/hello.rs`](../../apps/demo/src/hello.rs) sebagai contoh lengkap.

### Ringkas bootstrap (tanpa salin demo)

1. Depend `samara_core` dalam `Cargo.toml` app.
2. Bootstrap seperti [`apps/samara/src/main.rs`](../../apps/samara/src/main.rs) / [`apps/demo/src/main.rs`](../../apps/demo/src/main.rs): DB → `bridge_app_migrations` (jika ada domain) → `run_migrations` → `run_app_migrations` → `seed_super_admin` → `modules::register` → `AppState` → `build_app`.
3. `build_app` gabung `extra` dengan route teras **sebelum** middleware paksa tukar kata laluan / pelawat, kemudian sesi, CORS, CSP.

## Env penting

| Pemboleh ubah | Lalai | Kegunaan |
|---|---|---|
| `DATABASE_URL` | — | PostgreSQL |
| `APP_NAME` | `PROJECT SAMARA` | Nama pada UI / emel |
| `SESSION_COOKIE` | `samara.sid` | Nama cookie sesi |
| `ALLOWED_ORIGIN` | — | CORS + semakan Origin |
| `SESSION_SECURE` | `false` | Cookie `Secure` + HSTS |
| `TRUST_PROXY` | `false` | Hormati `X-Forwarded-For` |
| `CAPTCHA_SECRET` | rawak | HMAC CAPTCHA (≥16 aksara) |
| `ADMIN_EMEL` / `ADMIN_PASSWORD` | — | Seed Super Admin |
| `SMTP_*` | — | Mel (opsional; tanpa host = log konsol) |
| `DEMO_BIND_ADDR` | `127.0.0.1:3501` | Port `samara_demo` sahaja (jangan kongsi `BIND_ADDR`) |
| `DEMO_ALLOWED_ORIGIN` | ikut bind demo | CORS/Origin untuk demo |

## API enjin berguna

- `samara_core::ENGINE_VERSION` — versi semantik crate
- `samara_core::bridge_app_migrations(&db, &app_mig)` — pindah versi domain keluar `_sqlx_migrations` (**sebelum** enjin)
- `samara_core::run_migrations(&db)` — migrasi skema enjin (`_sqlx_migrations`)
- `samara_core::run_app_migrations(&db, &app_mig)` — migrasi domain (`_samara_app_migrations`)
- `GET /health` · `GET /health/ready` — liveness / readiness
- `samara_core::app::build_app(state, &cfg, extra)` — router siap produksi
- `samara_core::app::seed_super_admin(...)` — admin pertama
- `samara_core::routes::core_routes(&state)` — route teras (`Router<AppState>`)
- `samara_core::routes::core_router(state)` — route teras + middleware + state
- `samara_core::app::html_page(template, app_name)` — ganti `{{APP_NAME}}`

Templat HTML enjin menggunakan placeholder `{{APP_NAME}}`. Nama global JS (`samaraAddress`, `samaraRoles`, …) kekal sebagai identiti enjin.

## Ujian

```bash
cargo test -p samara_core
```

## Modul (enable / disable)

1. Daftarkan spesifikasi semasa boot:

```rust
use samara_core::services::modules::{self, ModuleSpec};

let modules = modules::register(&db, &[ModuleSpec {
    kod: "hello",
    nama: "Hello",
    keterangan: "Contoh",
    sort_order: 200,
    menu_title: Some("Hello"),
    menu_url: Some("/demo/hello"),
    menu_icon: Some("👋"),
    roles: &["SUPER_ADMIN", "PEGAWAI"],
}]).await?;
// masukkan `modules` ke AppState
```

2. Lindungi handler modul dengan gate:

```rust
async fn handler(State(s): State<AppState>, ...) -> Result<..., AppError> {
    modules::ensure_enabled(&s, "hello").await?;
    // ...
}
```

3. Super Admin urus di `/admin/modules` (atau `PATCH /api/admin/modules/:kod`).

Nyahaktif → route modul pulangkan 404, item menu `is_active = false`. Tiada muat semula proses diperlukan untuk bendera runtime.

## Had

- Tiada plugin dinamis (`dylib`).
- Seed alamat PROMIS kekal dalam migrasi enjin (boleh diganti kemudian).

## Backlog

**Selesai (0.2):** migrasi app berasingan; CHANGELOG/semver; `/health`; kebenaran enjin; notifikasi pinjaman lewat; deploy/release docs.  
**Produk:** carian global (`/cari`) merentas modul domain.  
**Tangguh:** chat, Elasticsearch, `dylib`.
