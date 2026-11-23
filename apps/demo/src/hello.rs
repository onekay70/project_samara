//! Modul domain contoh: halaman + API ringkas, dilindungi gate modul.

use axum::{
    extract::State,
    response::Html,
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};

use samara_core::{
    app::html_page,
    error::AppError,
    middleware::{AuthUser, PageUser},
    services::modules,
    state::AppState,
};

pub const KOD: &str = "hello";

const PAGE: &str = r#"<!DOCTYPE html>
<html lang="ms">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Hello · {{APP_NAME}}</title>
  <link rel="stylesheet" href="/static/css/style.css" />
</head>
<body>
  <header class="topbar">
    <div class="brand-name">{{APP_NAME}}</div>
    <a href="/portal">← Portal</a>
  </header>
  <main class="wrap" style="padding:2rem;max-width:40rem;margin:auto">
    <h1>Modul Hello</h1>
    <p>Modul domain contoh. Boleh dinyahaktifkan di <a href="/admin/modules">/admin/modules</a>.</p>
    <p>API: <code>GET /api/hello</code> (perlu log masuk).</p>
    <pre id="out" style="background:#f4f4f0;padding:1rem;border-radius:8px">Memuatkan…</pre>
  </main>
  <script>
    fetch('/api/hello', { credentials: 'same-origin' })
      .then(r => r.json().then(d => ({ ok: r.ok, d })))
      .then(({ ok, d }) => {
        document.getElementById('out').textContent = JSON.stringify(d, null, 2);
        if (!ok) document.getElementById('out').style.color = '#b3453a';
      })
      .catch(e => { document.getElementById('out').textContent = String(e); });
  </script>
</body>
</html>
"#;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/demo/hello", get(page))
        .route("/api/hello", get(api_hello))
}

async fn page(
    State(s): State<AppState>,
    PageUser(_): PageUser,
) -> Result<Html<String>, AppError> {
    modules::ensure_enabled(&s, KOD)?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn api_hello(
    State(s): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD)?;
    Ok(Json(json!({
        "mesej": "Assalamualaikum dari modul Hello",
        "pengguna": user.nama_penuh,
        "role": user.role,
        "roles": user.roles,
    })))
}
