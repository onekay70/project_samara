//! `samara new <nama>` — scaffold aplikasi nipis di atas samara_core
//! (menyalin corak `apps/demo`).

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
    let mut args = env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    match cmd.as_str() {
        "new" => {
            let name = args.next().ok_or_else(|| {
                anyhow::anyhow!(
                    "guna: samara new <nama_app>\ncontoh: cargo run -p samara_cli -- new sekolah"
                )
            })?;
            cmd_new(&name)?;
        }
        "help" | "--help" | "-h" | "" => print!("{HELP}"),
        other => anyhow::bail!("perintah tidak dikenali: {other}\n\n{HELP}"),
    }
    Ok(())
}

const HELP: &str = r#"samara — scaffold aplikasi di atas samara_core

Guna:
  cargo run -p samara_cli -- new <nama_app>
  # atau binary: target/debug/samara-cli new <nama_app>

Contoh:
  cargo run -p samara_cli -- new sekolah
  cargo run -p sekolah

Hasil:
  apps/<nama>/  (salinan corak apps/demo)
  + member ditambah ke Cargo.toml workspace

Panduan modul: crates/samara_core/README.md
"#;

fn cmd_new(name: &str) -> anyhow::Result<()> {
    let name = name.trim();
    validate_name(name)?;

    let root = workspace_root()?;
    let demo_src = root.join("apps/demo/src");
    if !demo_src.join("main.rs").is_file() || !demo_src.join("hello.rs").is_file() {
        anyhow::bail!("template apps/demo tidak jumpa di {}", root.display());
    }

    let app_dir = root.join("apps").join(name);
    if app_dir.exists() {
        anyhow::bail!("folder sudah wujud: {}", app_dir.display());
    }
    fs::create_dir_all(app_dir.join("src"))?;

    let pkg = name;
    let bin = name.replace('-', "_");

    fs::write(
        app_dir.join("Cargo.toml"),
        format!(
            r#"[package]
name    = "{pkg}"
version = "0.1.0"
edition = "2021"
publish = false
description = "Aplikasi SAMARA dijana oleh `samara new`."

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

    let mut main_src = fs::read_to_string(demo_src.join("main.rs"))?;
    main_src = main_src.replace("samara_demo", &bin);
    main_src = main_src.replace(
        "SAMARA Demo — bukti enjin: produk nipis + satu modul domain.",
        &format!("Aplikasi `{name}` dijana oleh `samara new`."),
    );

    fs::write(app_dir.join("src/main.rs"), main_src)?;
    fs::copy(demo_src.join("hello.rs"), app_dir.join("src/hello.rs"))?;

    add_workspace_member(&root, &format!("apps/{name}"))?;

    println!("✅ Aplikasi dicipta: apps/{name}");
    println!("   Seterusnya:");
    println!("     1. Edit apps/{name}/src/hello.rs  (atau salin → modul domain)");
    println!("     2. cargo run -p {pkg}");
    println!("     3. http://127.0.0.1:3501/login → /demo/hello");
    println!("   Panduan: crates/samara_core/README.md");
    Ok(())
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
    if name == "demo" || name == "samara" || name == "samara_core" || name == "samara_cli" {
        anyhow::bail!("nama '{name}' dikhaskan");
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
