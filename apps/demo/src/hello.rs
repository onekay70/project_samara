//! Modul domain contoh: halaman + API ringkas.
//! Ini corak yang digunakan oleh aplikasi produk di atas `samara_core`.

use axum::{
    extract::State,
    response::Html,
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};

use samara_core::{
    app::html_page,
    middleware::{AuthUser, PageUser},
    state::AppState,
};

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
    <p>Ini modul domain contoh yang digabung melalui
      <code>build_app(state, &amp;cfg, hello::router())</code>.</p>
    <p>API: <code>GET /api/hello</code> (perlu log masuk).</p>
    <pre id="out" style="background:#f4f4f0;padding:1rem;border-radius:8px">Memuatkan…</pre>
  </main>
  <script>
    fetch('/api/hello', { credentials: 'same-origin' })
      .then(r => r.json())
      .then(d => { document.getElementById('out').textContent = JSON.stringify(d, null, 2); })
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

async fn page(State(s): State<AppState>, PageUser(_): PageUser) -> Html<String> {
    html_page(PAGE, &s.app_name)
}

async fn api_hello(user: AuthUser) -> Json<Value> {
    Json(json!({
        "mesej": "Assalamualaikum dari modul Hello",
        "pengguna": user.nama_penuh,
        "role": user.role,
        "roles": user.roles,
    }))
}
