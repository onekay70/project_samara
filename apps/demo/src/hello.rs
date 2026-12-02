//! Modul domain contoh: halaman + API ringkas, dilindungi gate modul.
//! UI ikut shell standard enjin (theme.css / topbar / sidebar).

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

/// Shell sama seperti templat portal enjin — CSS/JS dari `/static` samara_core.
const PAGE: &str = r#"<!DOCTYPE html>
<html lang="ms" data-theme="light">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>Hello · {{APP_NAME}}</title>
<link rel="stylesheet" href="/static/css/theme.css" />
<link rel="stylesheet" href="/static/css/style.css" />
</head>
<body>

<header class="topbar">
  <div class="topbar-inner">
    <div class="brand">
      <div class="brand-mark">PS</div>
      <div>
        <div class="brand-name">{{APP_NAME}}</div>
        <div class="brand-sub">Modul Hello</div>
      </div>
    </div>
    <button class="nav-toggle" id="sidebar-toggle" aria-label="Menu">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none"
           stroke="currentColor" stroke-width="2" stroke-linecap="round">
        <line x1="3" y1="6" x2="21" y2="6"/>
        <line x1="3" y1="12" x2="21" y2="12"/>
        <line x1="3" y1="18" x2="21" y2="18"/>
      </svg>
    </button>
    <nav class="topnav" id="topnav">
      <div class="theme-switch"></div>
      <div class="user-menu"></div>
    </nav>
  </div>
</header>

<div class="layout-admin">
  <aside class="sidebar" id="sidebar"></aside>

  <main class="container" style="max-width:none; margin:0; width:100%; min-width:0;">
    <div class="page-head" style="display:flex;justify-content:space-between;align-items:flex-end;gap:16px;flex-wrap:wrap;">
      <div>
        <h1>Modul Hello</h1>
        <p>Modul domain contoh di atas enjin. Boleh dinyahaktifkan di
          <a href="/admin/modules">/admin/modules</a>.</p>
      </div>
      <a class="btn btn-secondary" href="/portal/dashboard">← Portal Saya</a>
    </div>

    <div class="card">
      <div class="card-head">
        <h2>Respons API</h2>
        <div class="meta"><code>GET /api/hello</code></div>
      </div>
      <pre id="out" style="margin:0;padding:16px;background:var(--bg-2,#f4f4f0);border-radius:8px;overflow:auto">Memuatkan…</pre>
    </div>
  </main>
</div>

<footer class="foot">© 2025 {{APP_NAME}}</footer>

<script src="/static/js/theme.js"></script>
<script src="/static/js/i18n.js"></script>
<script src="/static/js/user-menu.js"></script>
<script src="/static/js/sidebar.js"></script>
<script>
  document.getElementById('sidebar-toggle')?.addEventListener('click', () => {
    document.getElementById('sidebar')?.classList.toggle('open');
  });
  fetch('/api/hello', { credentials: 'same-origin' })
    .then(r => r.json().then(d => ({ ok: r.ok, d })))
    .then(({ ok, d }) => {
      const el = document.getElementById('out');
      el.textContent = JSON.stringify(d, null, 2);
      if (!ok) el.style.color = 'var(--danger, #b3453a)';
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
    modules::ensure_enabled(&s, KOD).await?;
    Ok(html_page(PAGE, &s.app_name))
}

async fn api_hello(
    State(s): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, AppError> {
    modules::ensure_enabled(&s, KOD).await?;
    Ok(Json(json!({
        "mesej": "Assalamualaikum dari modul Hello",
        "pengguna": user.nama_penuh,
        "role": user.role,
        "roles": user.roles,
    })))
}
