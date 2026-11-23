//! `samara-cli` — scaffold aplikasi di atas samara_core.
//!
//!   cargo run -p samara_cli -- new <nama> [--module <kod>] [--port <n>]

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
        "help" | "--help" | "-h" => print!("{HELP}"),
        other => anyhow::bail!("perintah tidak dikenali: {other}\n\n{HELP}"),
    }
    Ok(())
}

const HELP: &str = r#"samara-cli — scaffold aplikasi di atas samara_core

Guna:
  cargo run -p samara_cli -- new <nama_app> [pilihan]
  # atau: target/debug/samara-cli new <nama_app>

Pilihan:
  --module <kod>   Nama modul domain (lalai = nama_app, _ ganti -)
  --port <n>       Port bind lalai (lalai = 3510 + hash nama)

Contoh:
  cargo run -p samara_cli -- new sekolah
  cargo run -p samara_cli -- new klinik --module pesakit --port 3520
  cargo run -p sekolah

Hasil:
  apps/<nama>/src/main.rs + <modul>.rs
  apps/<nama>/migrations/   (sedia untuk skema domain)
  + member dalam Cargo.toml workspace

Panduan: crates/samara_core/README.md
"#;

struct NewOpts {
    name:   String,
    module: String,
    port:   u16,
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
                    let v = args.get(i).ok_or_else(|| anyhow::anyhow!("--module perlukan nilai"))?;
                    module = Some(v.clone());
                }
                "--port" => {
                    i += 1;
                    let v = args.get(i).ok_or_else(|| anyhow::anyhow!("--port perlukan nilai"))?;
                    port = Some(v.parse().map_err(|_| anyhow::anyhow!("--port tidak sah: {v}"))?);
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
        "# Letak migrasi domain di sini (sqlx). Kongsi _sqlx_migrations dengan enjin;\n\
         # guna set_ignore_missing(true) bila jalankan migrator app.\n",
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
        &bin,
        &name,
        &module,
        &title,
        &env_prefix,
        port,
        &cookie,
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
    s = s.replace("pub const KOD: &str = \"hello\";", &format!("pub const KOD: &str = \"{module}\";"));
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

fn transform_main(
    src: &str,
    bin: &str,
    name: &str,
    module: &str,
    title: &str,
    env_prefix: &str,
    port: u16,
    cookie: &str,
) -> String {
    let mut s = src.to_owned();
    s = s.replace("samara_demo", bin);
    s = s.replace(
        "SAMARA Demo — bukti enjin: produk nipis + satu modul domain.",
        &format!("Aplikasi `{name}` dijana oleh samara-cli (modul `{module}`)."),
    );
    s = s.replace(
        "//! Lalai: http://127.0.0.1:3501  (port berbeza daripada apps/samara)",
        &format!("//! Lalai: http://127.0.0.1:{port}"),
    );
    s = s.replace("mod hello;", &format!("mod {module};"));
    s = s.replace("hello::KOD", &format!("{module}::KOD"));
    s = s.replace("hello::router()", &format!("{module}::router()"));
    s = s.replace("nama: \"Hello\"", &format!("nama: \"{title}\""));
    s = s.replace(
        "keterangan: \"Modul domain contoh (API + halaman)\"",
        &format!("keterangan: \"Modul domain {title}\""),
    );
    s = s.replace("menu_title: Some(\"Hello (Demo)\")", &format!("menu_title: Some(\"{title}\")"));
    s = s.replace("menu_url: Some(\"/demo/hello\")", &format!("menu_url: Some(\"/{module}\")"));
    s = s.replace(
        ".unwrap_or_else(|_| format!(\"{} Demo\", DEFAULT_APP_NAME))",
        &format!(".unwrap_or_else(|_| \"{title}\".into())"),
    );
    s = s.replace(
        "app::{build_app, env_flag, seed_super_admin, AppConfig, DEFAULT_APP_NAME}",
        "app::{build_app, env_flag, seed_super_admin, AppConfig}",
    );
    s = s.replace(
        ".unwrap_or_else(|_| \"demo.sid\".into())",
        &format!(".unwrap_or_else(|_| \"{cookie}\".into())"),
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
    let addr: SocketAddr = std::env::var("{env_prefix}_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:{port}".into())
        .parse()
        .context("{env_prefix}_BIND_ADDR tidak sah")?;
    let allowed_origin = std::env::var("{env_prefix}_ALLOWED_ORIGIN")
        .unwrap_or_else(|_| format!("http://{{addr}}"));"#
        ),
    );
    s = s.replace(
        "buka /login kemudian /demo/hello",
        &format!("buka /login kemudian /{module}"),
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
