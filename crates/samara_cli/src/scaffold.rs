//! `samara-cli scaffold from-json` — jana migrasi, katalog, OpenAPI dari spek JSON.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{bail, Context, Result};
use samara_core::services::module_registry::{
    generate_migration_sql, generate_openapi_fragment, validate_spec, ModuleJsonSpec,
};

pub struct FromJsonOpts {
    pub spec_path: PathBuf,
    pub app: String,
}

impl FromJsonOpts {
    pub fn parse(args: &[String]) -> Result<Self> {
        let mut spec_path: Option<PathBuf> = None;
        let mut app = "samara".to_string();
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--app" => {
                    i += 1;
                    app = args.get(i).cloned().context("--app perlukan nilai")?;
                }
                "-h" | "--help" => bail!("usage"),
                other if !other.starts_with('-') && spec_path.is_none() => {
                    spec_path = Some(PathBuf::from(other));
                }
                other => bail!("argumen tidak dikenali: {other}"),
            }
            i += 1;
        }
        let spec_path = spec_path.context("laluan fail JSON spek wajib")?;
        Ok(Self { spec_path, app })
    }
}

pub fn cmd_from_json(opts: FromJsonOpts) -> Result<()> {
    let root = find_workspace_root()?;
    let raw = fs::read_to_string(&opts.spec_path)
        .with_context(|| format!("baca {}", opts.spec_path.display()))?;
    let parsed: ModuleJsonSpec = serde_json::from_str(&raw).context("parse JSON spek")?;
    let spec = validate_spec(parsed).map_err(|e| anyhow::anyhow!(e))?;

    let app_dir = root.join("apps").join(&opts.app);
    if !app_dir.is_dir() {
        bail!("folder app tidak dijumpai: {}", app_dir.display());
    }

    let mig_dir = app_dir.join("migrations");
    fs::create_dir_all(&mig_dir)?;
    let ts = migration_timestamp();
    let mig_name = format!("{ts}_mod_{}.sql", spec.kod);
    let mig_path = mig_dir.join(&mig_name);
    let sql = generate_migration_sql(&spec).map_err(|e| anyhow::anyhow!(e))?;
    fs::write(&mig_path, sql).with_context(|| format!("tulis {}", mig_path.display()))?;

    let reg_dir = app_dir.join("registry");
    fs::create_dir_all(&reg_dir)?;
    let cat_path = reg_dir.join(format!("{}.json", spec.kod));
    let cat = serde_json::to_string_pretty(&spec)?;
    fs::write(&cat_path, cat + "\n")?;

    // OpenAPI fragment: gabung spek sedia ada dalam registry/ + spek ini
    let mut all_specs = load_catalog_specs(&reg_dir)?;
    if !all_specs.iter().any(|s| s.kod == spec.kod) {
        all_specs.push(spec.clone());
    } else {
        all_specs.retain(|s| s.kod != spec.kod);
        all_specs.push(spec.clone());
    }
    all_specs.sort_by(|a, b| a.kod.cmp(&b.kod));
    let fragment = generate_openapi_fragment(&all_specs);
    let static_dir = app_dir.join("static");
    fs::create_dir_all(&static_dir)?;
    let oas_path = static_dir.join("openapi.registry.json");
    fs::write(&oas_path, serde_json::to_string_pretty(&fragment)? + "\n")?;

    println!("OK scaffold modul `{}`", spec.kod);
    println!("  migrasi : {}", mig_path.display());
    println!("  katalog : {}", cat_path.display());
    println!("  openapi : {}", oas_path.display());
    println!("  UI      : /registry/{} (shared handler)", spec.kod);
    println!("Nota: jalankan migrasi app pada DB ujian/dev; jangan production tanpa semakan.");
    Ok(())
}

fn load_catalog_specs(dir: &Path) -> Result<Vec<ModuleJsonSpec>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut entries: Vec<_> = fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&p)?;
        let parsed: ModuleJsonSpec = serde_json::from_str(&raw)
            .with_context(|| format!("katalog rosak: {}", p.display()))?;
        let spec =
            validate_spec(parsed).map_err(|err| anyhow::anyhow!("{}: {err}", p.display()))?;
        out.push(spec);
    }
    Ok(out)
}

fn migration_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Prefiks 2026… supaya selepas migrasi domain sedia ada (20250101…).
    format!("2026{:010}", secs % 10_000_000_000)
}

fn find_workspace_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir()?;
    for _ in 0..8 {
        if dir.join("Cargo.toml").is_file() && dir.join("crates").is_dir() {
            return Ok(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    bail!("root workspace SAMARA tidak dijumpai (cari dari CWD)")
}
