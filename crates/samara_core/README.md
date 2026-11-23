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

Contoh nyata: `cargo run -p samara_demo` → http://127.0.0.1:3501/demo/hello (selepas log masuk).

## Cara guna dalam app baharu

1. Tambah member workspace dan dependensi:

```toml
# apps/my_app/Cargo.toml
[dependencies]
samara_core = { path = "../../crates/samara_core" }
axum = { version = "0.7", features = ["macros"] }
# … tokio, sqlx, dotenvy, tracing, …
```

2. Bootstrap seperti [`apps/samara/src/main.rs`](../../apps/samara/src/main.rs): sambung DB, `samara_core::run_migrations`, `seed_super_admin`, bina `AppState`, kemudian:

```rust
use axum::{routing::get, Router};
use samara_core::{app::{build_app, AppConfig}, state::AppState};

mod modul_x {
    use axum::{routing::get, Json, Router};
    use samara_core::state::AppState;

    pub fn router() -> Router<AppState> {
        Router::new().route("/api/modul-x", get(|| async { Json("ok") }))
    }
}

let extra = modul_x::router(); // Router<AppState>, belum with_state
let app = build_app(state, &cfg, extra)?;
```

`build_app` menggabungkan `extra` dengan route teras **sebelum** middleware paksa tukar kata laluan / pelawat, kemudian memasang sesi, CORS, CSP dan had body.

3. Daftarkan item menu melalui UI **Menu Sistem** (atau seed SQL) supaya muncul di sidebar.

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

## API enjin berguna

- `samara_core::run_migrations(&db)` — migrasi skema enjin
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
    modules::ensure_enabled(&s, "hello")?;
    // ...
}
```

3. Super Admin urus di `/admin/modules` (atau `PATCH /api/admin/modules/:kod`).

Nyahaktif → route modul pulangkan 404, item menu `is_active = false`. Tiada muat semula proses diperlukan untuk bendera runtime.

## Had

- Tiada plugin dinamis (`dylib`).
- Seed alamat PROMIS kekal dalam migrasi enjin (boleh diganti kemudian).
