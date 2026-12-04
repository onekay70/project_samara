//! `samara-cli` — scaffold app + tambah modul domain + JSON registry scaffolder.
//!
//!   cargo run -p samara_cli -- new <nama> [--module <kod>] [--port <n>]
//!   cargo run -p samara_cli -- module add <kod> [--app samara]
//!   cargo run -p samara_cli -- scaffold from-json <spec.json> [--app samara]

mod scaffold;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    if let Err(e) = run() {
        eprintln!("ralat: {e:#}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> anyhow::Result<()> {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        print!("{HELP}");
        return Ok(());
    }
    let cmd = args.remove(0);
    match cmd.as_str() {
        "new" => {
            let opts = NewOpts::parse(&args)?;
            cmd_new(opts)?;
        }
        "module" => {
            let sub = args.first().map(String::as_str).unwrap_or("");
            match sub {
                "add" => {
                    let opts = ModuleAddOpts::parse(&args[1..])?;
                    cmd_module_add(opts)?;
                }
                "help" | "--help" | "-h" | "" => print!("{HELP}"),
                other => anyhow::bail!("subperintah module tidak dikenali: {other}\n\n{HELP}"),
            }
        }
        "scaffold" => {
            let sub = args.first().map(String::as_str).unwrap_or("");
            match sub {
                "from-json" => {
                    let opts = scaffold::FromJsonOpts::parse(&args[1..])?;
                    scaffold::cmd_from_json(opts)?;
                }
                "help" | "--help" | "-h" | "" => print!("{HELP}"),
                other => anyhow::bail!("subperintah scaffold tidak dikenali: {other}\n\n{HELP}"),
            }
        }
        "help" | "--help" | "-h" => print!("{HELP}"),
        other => anyhow::bail!("perintah tidak dikenali: {other}\n\n{HELP}"),
    }
    Ok(())
}

const HELP: &str = r#"samara-cli — scaffold aplikasi & modul di atas samara_core

Guna:
  cargo run -p samara_cli -- new <nama_app> [--module <kod>] [--port <n>]
  cargo run -p samara_cli -- module add <kod> [--app <nama>] [--icon <emoji>] [--sort <n>]
  cargo run -p samara_cli -- scaffold from-json <spec.json> [--app samara]

Contoh app baharu:
  cargo run -p samara_cli -- new sekolah
  cargo run -p samara_cli -- new klinik --module pesakit --port 3520

Contoh modul dalam app sedia ada (salin kit + wire):
  cargo run -p samara_cli -- module add sekolah
  cargo run -p samara_cli -- module add pesakit --app samara --icon 🏫 --sort 230

Contoh Module Registry (JSON → migrasi + katalog + OpenAPI):
  cargo run -p samara_cli -- scaffold from-json crates/samara_cli/fixtures/demo_rekod.json

Kit: _templates/modul_domain/
Panduan: crates/samara_core/README.md
"#;

struct NewOpts {
    name: String,
    module: String,
    port: u16,
}

impl NewOpts {
    fn parse(args: &[String]) -> anyhow::Result<Self> {
        let mut name: Option<String> = None;
        let mut module: Option<String> = None;
        let mut port: Option<u16> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--module" => {
                    i += 1;
                    let v = args
                        .get(i)
                        .ok_or_else(|| anyhow::anyhow!("--module perlukan nilai"))?;
                    module = Some(v.clone());
                }
                "--port" => {
                    i += 1;
                    let v = args
                        .get(i)
                        .ok_or_else(|| anyhow::anyhow!("--port perlukan nilai"))?;
                    port = Some(
                        v.parse()
                            .map_err(|_| anyhow::anyhow!("--port tidak sah: {v}"))?,
                    );
                }
                "--help" | "-h" => {
                    print!("{HELP}");
                    std::process::exit(0);
                }
                flag if flag.starts_with('-') => {
                    anyhow::bail!("pilihan tidak dikenali: {flag}");
                }
                val => {
                    if name.is_some() {
                        anyhow::bail!("nama app sudah ditetapkan; argumen lebih: {val}");
                    }
                    name = Some(val.to_string());
                }
            }
            i += 1;
        }
        let name = name.ok_or_else(|| {
            anyhow::anyhow!("guna: samara-cli new <nama_app> [--module <kod>] [--port <n>]")
        })?;
        validate_name(&name)?;
        let module = module.unwrap_or_else(|| name.replace('-', "_"));
        validate_module(&module)?;
        let port = port.unwrap_or_else(|| default_port(&name));
        if port < 1024 {
            anyhow::bail!("port mesti ≥ 1024");
        }
        Ok(Self { name, module, port })
    }
}

fn cmd_new(opts: NewOpts) -> anyhow::Result<()> {
    let NewOpts { name, module, port } = opts;
    let root = workspace_root()?;
    let demo_src = root.join("apps/demo/src");
    if !demo_src.join("main.rs").is_file() || !demo_src.join("hello.rs").is_file() {
        anyhow::bail!("template apps/demo tidak jumpa di {}", root.display());
    }

    let app_dir = root.join("apps").join(&name);
    if app_dir.exists() {
        anyhow::bail!("folder sudah wujud: {}", app_dir.display());
    }
    fs::create_dir_all(app_dir.join("src"))?;
    fs::create_dir_all(app_dir.join("migrations"))?;
    fs::write(
        app_dir.join("migrations/.gitkeep"),
        "# Letak migrasi domain di sini (sqlx).\n\
         # Boot: bridge_app_migrations → run_migrations → run_app_migrations.\n\
         # Tracking domain: _samara_app_migrations (bukan _sqlx_migrations).\n",
    )?;

    let pkg = &name;
    let bin = name.replace('-', "_");
    let title = title_case(&module);
    let env_prefix = bin.to_ascii_uppercase();
    let cookie = format!("{bin}.sid");

    fs::write(
        app_dir.join("Cargo.toml"),
        format!(
            r#"[package]
name    = "{pkg}"
version = "0.1.0"
edition = "2021"
publish = false
description = "Aplikasi SAMARA dijana oleh samara-cli."

[[bin]]
name = "{bin}"
path = "src/main.rs"

[dependencies]
samara_core = {{ path = "../../crates/samara_core" }}

axum       = {{ version = "0.7", features = ["macros"] }}
tokio      = {{ version = "1", features = ["full"] }}
sqlx       = {{ version = "0.8", features = [
    "runtime-tokio-rustls", "postgres", "uuid", "chrono", "macros", "migrate", "json"
] }}
serde      = {{ version = "1", features = ["derive"] }}
serde_json = "1"
uuid       = {{ version = "1", features = ["v4", "serde"] }}
dotenvy    = "0.15"
anyhow     = "1"
tracing    = "0.1"
tracing-subscriber = {{ version = "0.3", features = ["env-filter"] }}
"#
        ),
    )?;

    // ---- modul domain (dari hello.rs) ----
    let mut mod_src = fs::read_to_string(demo_src.join("hello.rs"))?;
    mod_src = transform_hello_module(&mod_src, &module, &title);
    fs::write(app_dir.join("src").join(format!("{module}.rs")), mod_src)?;

    // ---- main.rs ----
    let mut main_src = fs::read_to_string(demo_src.join("main.rs"))?;
    main_src = transform_main(
        &main_src,
        &MainTemplateVars {
            bin: &bin,
            name: &name,
            module: &module,
            title: &title,
            env_prefix: &env_prefix,
            port,
            cookie: &cookie,
        },
    );
    fs::write(app_dir.join("src/main.rs"), main_src)?;

    add_workspace_member(&root, &format!("apps/{name}"))?;

    println!("✅ Aplikasi dicipta: apps/{name}");
    println!("   Modul:  {module}  →  /{module}  ·  /api/{module}");
    println!("   Port:   {port}  (env {env_prefix}_BIND_ADDR)");
    println!();
    println!("   Seterusnya:");
    println!("     cargo run -p {pkg}");
    println!("     http://127.0.0.1:{port}/login → /{module}");
    println!("     Toggle modul: /admin/modules");
    println!();
    println!("   Tambah skema domain: apps/{name}/migrations/");
    println!("   Panduan: crates/samara_core/README.md");
    Ok(())
}

fn transform_hello_module(src: &str, module: &str, title: &str) -> String {
    let mut s = src.to_owned();
    // Naik taraf r#" → r##" supaya HTML dengan href="#" / class="…" tidak putus string.
    s = s.replace("const PAGE: &str = r#\"", "const PAGE: &str = r##\"");
    s = s.replace("\n\"#;\n\npub fn router", "\n\"##;\n\npub fn router");
    s = s.replace(
        "pub const KOD: &str = \"hello\";",
        &format!("pub const KOD: &str = \"{module}\";"),
    );
    s = s.replace("title>Hello ·", &format!("title>{title} ·"));
    s = s.replace("Modul Hello", &format!("Modul {title}"));
    s = s.replace("GET /api/hello", &format!("GET /api/{module}"));
    s = s.replace("\"/demo/hello\"", &format!("\"/{module}\""));
    s = s.replace("\"/api/hello\"", &format!("\"/api/{module}\""));
    s = s.replace("fetch('/api/hello'", &format!("fetch('/api/{module}'"));
    s = s.replace(
        "Assalamualaikum dari modul Hello",
        &format!("Assalamualaikum dari modul {title}"),
    );
    // Topbar standard (BM + notif + roles) — selaras modul produk
    // r## kerana HTML ada href="#"
    s = s.replace(
        r##"    <nav class="topnav" id="topnav">
      <div class="theme-switch"></div>
      <div class="user-menu"></div>
    </nav>
  </div>
</header>"##,
        r##"    <nav class="topnav" id="topnav">
      <div class="theme-switch"></div>
      <button type="button" class="btn btn-ghost btn-sm lang-btn">
        <span class="lang-btn-label">BM</span>
      </button>
      <a href="#" id="notif-bell" class="notif-bell" title="Notifikasi">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor"
            stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/>
          <path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>
        </svg>
        <span id="notif-count" class="notif-badge" hidden>0</span>
      </a>
      <div class="user-menu"></div>
    </nav>
    <div id="notif-panel" class="notif-panel">
      <div class="notif-panel-head"><span>Notifikasi</span></div>
      <div id="notif-list" class="notif-list"></div>
    </div>
  </div>
</header>"##,
    );
    s = s.replace(
        r#"<script src="/static/js/theme.js"></script>
<script src="/static/js/i18n.js"></script>
<script src="/static/js/user-menu.js"></script>
<script src="/static/js/sidebar.js"></script>"#,
        r#"<script src="/static/js/theme.js"></script>
<script src="/static/js/i18n.js"></script>
<script src="/static/js/notifications.js"></script>
<script src="/static/js/roles.js"></script>
<script src="/static/js/user-menu.js"></script>
<script src="/static/js/sidebar.js"></script>"#,
    );
    s
}

struct MainTemplateVars<'a> {
    bin: &'a str,
    name: &'a str,
    module: &'a str,
    title: &'a str,
    env_prefix: &'a str,
    port: u16,
    cookie: &'a str,
}

fn transform_main(src: &str, vars: &MainTemplateVars<'_>) -> String {
    let mut s = src.to_owned();
    s = s.replace("samara_demo", vars.bin);
    s = s.replace(
        "SAMARA Demo — bukti enjin: produk nipis + satu modul domain.",
        &format!(
            "Aplikasi `{}` dijana oleh samara-cli (modul `{}`).",
            vars.name, vars.module
        ),
    );
    s = s.replace(
        "//! Lalai: http://127.0.0.1:3501  (port berbeza daripada apps/samara)",
        &format!("//! Lalai: http://127.0.0.1:{}", vars.port),
    );
    s = s.replace("mod hello;", &format!("mod {};", vars.module));
    s = s.replace("hello::KOD", &format!("{}::KOD", vars.module));
    s = s.replace("hello::router()", &format!("{}::router()", vars.module));
    s = s.replace("nama: \"Hello\"", &format!("nama: \"{}\"", vars.title));
    s = s.replace(
        "keterangan: \"Modul domain contoh (API + halaman)\"",
        &format!("keterangan: \"Modul domain {}\"", vars.title),
    );
    s = s.replace(
        "menu_title: Some(\"Hello (Demo)\")",
        &format!("menu_title: Some(\"{}\")", vars.title),
    );
    s = s.replace(
        "menu_url: Some(\"/demo/hello\")",
        &format!("menu_url: Some(\"/{}\")", vars.module),
    );
    s = s.replace(
        ".unwrap_or_else(|_| format!(\"{} Demo\", DEFAULT_APP_NAME))",
        &format!(".unwrap_or_else(|_| \"{}\".into())", vars.title),
    );
    s = s.replace(
        "app::{build_app, env_flag, seed_super_admin, AppConfig, DEFAULT_APP_NAME}",
        "app::{build_app, env_flag, seed_super_admin, AppConfig}",
    );
    s = s.replace(
        ".unwrap_or_else(|_| \"demo.sid\".into())",
        &format!(".unwrap_or_else(|_| \"{}\".into())", vars.cookie),
    );
    // Port & origin khusus app (jangan langgar BIND_ADDR produk)
    s = s.replace(
        r#"    // Jangan guna BIND_ADDR produk — .env dikongsi, demo mesti port sendiri.
    let addr: SocketAddr = std::env::var("DEMO_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3501".into())
        .parse()
        .context("DEMO_BIND_ADDR tidak sah")?;
    let allowed_origin = std::env::var("DEMO_ALLOWED_ORIGIN")
        .unwrap_or_else(|_| format!("http://{addr}"));"#,
        &format!(
            r#"    // Jangan guna BIND_ADDR produk — .env dikongsi; app baharu port sendiri.
    let addr: SocketAddr = std::env::var("{}_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:{}".into())
        .parse()
        .context("{}_BIND_ADDR tidak sah")?;
    let allowed_origin = std::env::var("{}_ALLOWED_ORIGIN")
        .unwrap_or_else(|_| format!("http://{{addr}}"));"#,
            vars.env_prefix, vars.port, vars.env_prefix, vars.env_prefix,
        ),
    );
    s = s.replace(
        "buka /login kemudian /demo/hello",
        &format!("buka /login kemudian /{}", vars.module),
    );
    s
}

fn title_case(s: &str) -> String {
    s.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn default_port(name: &str) -> u16 {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(16777619);
    }
    3510 + (h % 80) as u16
}

fn validate_name(name: &str) -> anyhow::Result<()> {
    if name.is_empty() {
        anyhow::bail!("nama kosong");
    }
    if !name.chars().next().unwrap().is_ascii_alphabetic() {
        anyhow::bail!("nama mesti bermula dengan huruf");
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        anyhow::bail!("nama hanya huruf, nombor, _ atau -");
    }
    if matches!(
        name,
        "demo" | "samara" | "samara_core" | "samara_cli" | "samara-cli"
    ) {
        anyhow::bail!("nama '{name}' dikhaskan");
    }
    Ok(())
}

fn validate_module(kod: &str) -> anyhow::Result<()> {
    if kod.is_empty() {
        anyhow::bail!("kod modul kosong");
    }
    if !kod.chars().next().unwrap().is_ascii_alphabetic() {
        anyhow::bail!("kod modul mesti bermula dengan huruf");
    }
    if !kod.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        anyhow::bail!("kod modul hanya huruf, nombor atau _ (Rust ident)");
    }
    if matches!(kod, "main" | "lib" | "mod" | "self" | "super" | "crate") {
        anyhow::bail!("kod modul '{kod}' dikhaskan Rust");
    }
    Ok(())
}

fn workspace_root() -> anyhow::Result<PathBuf> {
    let mut dir = env::current_dir()?;
    for _ in 0..8 {
        let cand = dir.join("Cargo.toml");
        if cand.is_file() {
            let t = fs::read_to_string(&cand)?;
            if t.contains("[workspace]") {
                return Ok(dir);
            }
        }
        if !dir.pop() {
            break;
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    Ok(manifest.join("../..").canonicalize()?)
}

fn add_workspace_member(root: &Path, member: &str) -> anyhow::Result<()> {
    let cargo = root.join("Cargo.toml");
    let mut t = fs::read_to_string(&cargo)?;
    let needle = format!("\"{member}\"");
    if t.contains(&needle) {
        return Ok(());
    }
    let marker = "members = [";
    let Some(start) = t.find(marker) else {
        anyhow::bail!("tidak jumpa members = [ dalam Cargo.toml root");
    };
    let after = start + marker.len();
    let Some(rel) = t[after..].find(']') else {
        anyhow::bail!("array members tidak ditutup");
    };
    t.insert_str(after + rel, &format!("\n    \"{member}\","));
    fs::write(&cargo, t)?;
    Ok(())
}

// =====================================================================
//  module add — salin kit + wire lib/main
// =====================================================================

struct ModuleAddOpts {
    kod: String,
    app: String,
    icon: String,
    sort: i32,
}

impl ModuleAddOpts {
    fn parse(args: &[String]) -> anyhow::Result<Self> {
        let mut kod: Option<String> = None;
        let mut app = "samara".to_string();
        let mut icon = "📋".to_string();
        let mut sort: Option<i32> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--app" => {
                    i += 1;
                    app = args
                        .get(i)
                        .ok_or_else(|| anyhow::anyhow!("--app perlukan nilai"))?
                        .clone();
                }
                "--icon" => {
                    i += 1;
                    icon = args
                        .get(i)
                        .ok_or_else(|| anyhow::anyhow!("--icon perlukan nilai"))?
                        .clone();
                }
                "--sort" => {
                    i += 1;
                    let v = args
                        .get(i)
                        .ok_or_else(|| anyhow::anyhow!("--sort perlukan nilai"))?;
                    sort = Some(v.parse().map_err(|_| anyhow::anyhow!("--sort tidak sah"))?);
                }
                flag if flag.starts_with('-') => anyhow::bail!("pilihan tidak dikenali: {flag}"),
                val => {
                    if kod.is_some() {
                        anyhow::bail!("kod modul sudah ditetapkan; argumen lebih: {val}");
                    }
                    kod = Some(val.to_string());
                }
            }
            i += 1;
        }
        let kod = kod.ok_or_else(|| {
            anyhow::anyhow!(
                "guna: samara-cli module add <kod> [--app samara] [--icon 📋] [--sort 230]"
            )
        })?;
        validate_module(&kod)?;
        if matches!(kod.as_str(), "inventori" | "peminjaman" | "hello") {
            anyhow::bail!(
                "kod '{kod}' biasanya sudah wujud — pilih nama lain atau padam manual dulu"
            );
        }
        let sort = sort.unwrap_or(300);
        Ok(Self {
            kod,
            app,
            icon,
            sort,
        })
    }
}

fn cmd_module_add(opts: ModuleAddOpts) -> anyhow::Result<()> {
    let ModuleAddOpts {
        kod,
        app,
        icon,
        sort,
    } = opts;
    let root = workspace_root()?;
    let kit = root.join("_templates/modul_domain");
    if !kit.join("modul_x.rs").is_file() {
        anyhow::bail!("kit tidak jumpa: {}", kit.display());
    }

    let app_dir = root.join("apps").join(&app);
    if !app_dir.join("src/main.rs").is_file() {
        anyhow::bail!("app tidak jumpa: {}", app_dir.display());
    }

    let title = title_case(&kod);
    let audit = kod.to_ascii_uppercase();

    // Destinasi
    let src_rs = app_dir.join("src").join(format!("{kod}.rs"));
    let html = app_dir.join("templates").join(format!("{kod}.html"));
    let js = app_dir.join("static/js").join(format!("{kod}.js"));
    let mig_dir = app_dir.join("migrations");
    fs::create_dir_all(app_dir.join("templates"))?;
    fs::create_dir_all(app_dir.join("static/js"))?;
    fs::create_dir_all(&mig_dir)?;

    if src_rs.exists() || html.exists() || js.exists() {
        anyhow::bail!(
            "fail modul '{kod}' sudah wujud dalam apps/{app} — batalkan untuk elak tulis ganti"
        );
    }

    let mig_name = next_migration_filename(&mig_dir, &kod)?;
    let mig_path = mig_dir.join(&mig_name);

    // Salin + replace placeholder
    write_replaced(&kit.join("modul_x.rs"), &src_rs, &kod, &title, &audit)?;
    write_replaced(&kit.join("modul_x.html"), &html, &kod, &title, &audit)?;
    write_replaced(&kit.join("modul_x.js"), &js, &kod, &title, &audit)?;
    write_replaced(
        &kit.join("20250101999999_modul_x.sql"),
        &mig_path,
        &kod,
        &title,
        &audit,
    )?;

    // Wire lib.rs (jika ada) atau main.rs mod
    let lib_path = app_dir.join("src/lib.rs");
    if lib_path.is_file() {
        wire_lib_mod(&lib_path, &kod)?;
    } else {
        wire_main_mod(&app_dir.join("src/main.rs"), &kod)?;
    }

    let main_path = app_dir.join("src/main.rs");
    wire_register_and_router(&main_path, &kod, &title, &icon, sort)?;

    // Pastikan ServeDir /app-static wujud untuk produk gaya samara
    let main_txt = fs::read_to_string(&main_path)?;
    if !main_txt.contains("/app-static") {
        println!("⚠️  apps/{app} tiada nest /app-static — JS modul di /app-static/js/{kod}.js mungkin 404.");
        println!("    Rujuk apps/samara/src/main.rs (ServeDir) jika perlu.");
    }

    println!("✅ Modul `{kod}` ditambah ke apps/{app}");
    println!("   src/{kod}.rs");
    println!("   templates/{kod}.html");
    println!("   static/js/{kod}.js");
    println!("   migrations/{mig_name}");
    println!("   + wire lib/main (register + merge router)");
    println!();
    println!("   Seterusnya: cargo run -p {app}");
    println!("   Halaman: /{kod}  ·  Toggle: /admin/modules");
    Ok(())
}

fn write_replaced(
    from: &Path,
    to: &Path,
    kod: &str,
    title: &str,
    audit: &str,
) -> anyhow::Result<()> {
    let mut s = fs::read_to_string(from)?;
    s = s.replace("modul_x", kod);
    s = s.replace("Modul X", title);
    s = s.replace("MODUL_X", audit);
    fs::write(to, s)?;
    Ok(())
}

fn next_migration_filename(dir: &Path, kod: &str) -> anyhow::Result<String> {
    let mut max: u64 = 20_250_101_000_000;
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(prefix) = name.split('_').next() {
                if let Ok(n) = prefix.parse::<u64>() {
                    max = max.max(n);
                }
            }
        }
    }
    Ok(format!("{}_{}.sql", max + 1, kod))
}

fn wire_lib_mod(lib: &Path, kod: &str) -> anyhow::Result<()> {
    let mut t = fs::read_to_string(lib)?;
    let line = format!("pub mod {kod};");
    if t.contains(&line) || t.contains(&format!("pub mod {kod} ")) {
        return Ok(());
    }
    if !t.ends_with('\n') {
        t.push('\n');
    }
    t.push_str(&line);
    t.push('\n');
    fs::write(lib, t)?;
    Ok(())
}

fn wire_main_mod(main: &Path, kod: &str) -> anyhow::Result<()> {
    let mut t = fs::read_to_string(main)?;
    let line = format!("mod {kod};");
    if t.contains(&line)
        || t.contains(&format!("use samara::{{{kod}"))
        || t.contains(&format!("{kod}::"))
    {
        // mungkin sudah diimport melalui crate lib
        if t.contains(&format!("mod {kod};")) {
            return Ok(());
        }
    }
    // Selepas baris `mod ...;` terakhir di bahagian atas, atau sebelum `use `
    if let Some(pos) = t.find("\nuse ") {
        t.insert_str(pos + 1, &format!("{line}\n"));
    } else {
        t = format!("{line}\n{t}");
    }
    fs::write(main, t)?;
    Ok(())
}

fn wire_register_and_router(
    main: &Path,
    kod: &str,
    title: &str,
    icon: &str,
    sort: i32,
) -> anyhow::Result<()> {
    let mut t = fs::read_to_string(main)?;
    if t.contains(&format!("{kod}::KOD")) {
        println!("ℹ️  ModuleSpec untuk {kod} nampak sudah ada — skip register.");
    } else {
        let spec = format!(
            r#"
        ModuleSpec {{
            kod: {kod}::KOD,
            nama: "{title}",
            keterangan: "Pengurusan {title} (CRUD + carian)",
            sort_order: {sort},
            menu_title: Some("{title}"),
            menu_url: Some("/{kod}"),
            menu_icon: Some("{icon}"),
            menu_group: None,
            roles: &["PEGAWAI"],
        }},"#
        );
        // Sisip sebelum penutup array register: cari `modules::register` kemudian `]).await`
        let Some(reg_at) = t.find("modules::register") else {
            anyhow::bail!(
                "tidak jumpa modules::register dalam main.rs — wire ModuleSpec secara manual"
            );
        };
        let after = &t[reg_at..];
        let Some(rel_end) = after.find("]).await") else {
            anyhow::bail!("tidak jumpa ]).await selepas modules::register");
        };
        let insert_at = reg_at + rel_end;
        t.insert_str(insert_at, &spec);
    }

    // Merge router
    if t.contains(&format!("{kod}::router()")) {
        println!("ℹ️  router() untuk {kod} nampak sudah ada — skip merge.");
    } else if let Some(pos) = find_router_merge_point(&t) {
        t.insert_str(pos, &format!(".merge({kod}::router())"));
    } else {
        anyhow::bail!(
            "tidak jumpa corak router untuk merge — tambah `.merge({kod}::router())` secara manual"
        );
    }

    ensure_samara_use_import(&mut t, kod);

    fs::write(main, t)?;
    Ok(())
}

/// Pastikan `use samara::{..., kod, ...}` mengandungi modul (elak false-positive dari "/kod" dalam string).
fn ensure_samara_use_import(t: &mut String, kod: &str) {
    const PREFIX: &str = "use samara::{";
    let Some(start) = t.find(PREFIX) else { return };
    let after = start + PREFIX.len();
    let Some(rel) = t[after..].find('}') else {
        return;
    };
    let end = after + rel;
    let inside = &t[after..end];
    if inside.split(',').any(|p| p.trim() == kod) {
        return;
    }
    t.insert_str(after, &format!("{kod}, "));
}

/// Cari titik selepas `something::router()` untuk sisip `.merge(...)`.
fn find_router_merge_point(t: &str) -> Option<usize> {
    // Utama: `let extra = ...router()...;` — sisip sebelum `;` pada baris extra
    if let Some(extra_at) = t.find("let extra =") {
        let line_end = t[extra_at..].find(';')?;
        return Some(extra_at + line_end);
    }
    // Demo: build_app(state, &cfg, hello::router())
    let needle = "build_app(state, &cfg, ";
    let at = t.find(needle)?;
    let start = at + needle.len();
    // jumpa penutup `)` berpasangan mudah: cari `)?` atau `);` selepas router
    let rest = &t[start..];
    if let Some(r) = rest.find("::router()") {
        let after_router = start + r + "::router()".len();
        return Some(after_router);
    }
    None
}
