//! Penjana migrasi: baca `promis.kod` (negeri, bandar, poskod) dan tulis migrasi SQL
//! SAMARA (`migrations/20240101000014_kod_rujukan_promis.sql`).
//! Baca sahaja daripada PROMIS. Jalankan: `cargo run --example gen_promis_seed`.
use sqlx::{postgres::PgConnectOptions, PgPool, Row};
use std::{fmt::Write as _, str::FromStr};

fn q(s: &str) -> String {
    format!("'{}'", s.trim().replace('\'', "''"))
}
fn b(v: bool) -> &'static str {
    if v {
        "TRUE"
    } else {
        "FALSE"
    }
}

/// Negeri khas PROMIS yang bukan negeri sebenar — diimport tetapi TIDAK aktif.
const NEGERI_TIDAK_AKTIF: [&str; 2] = ["98", "99"];

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let opts = PgConnectOptions::from_str(&std::env::var("DATABASE_URL")?)?;
    let p = PgPool::connect_with(opts.database("promis")).await?;

    let negeri =
        sqlx::query("SELECT id, kod, keterangan, flag_aktif FROM kod.negeri ORDER BY turutan, id")
            .fetch_all(&p)
            .await?;
    let bandar =
        sqlx::query("SELECT id, id_negeri, keterangan, flag_aktif FROM kod.bandar ORDER BY id")
            .fetch_all(&p)
            .await?;
    let poskod =
        sqlx::query("SELECT id, id_bandar, flag_aktif FROM kod.poskod ORDER BY id_bandar, id")
            .fetch_all(&p)
            .await?;

    // id negeri PROMIS -> kod negeri SAMARA
    let mut neg_kod = std::collections::HashMap::new();
    for r in &negeri {
        let kod: String = r.get::<Option<String>, _>("kod").expect("negeri tanpa kod");
        neg_kod.insert(r.get::<String, _>("id"), kod.trim().to_uppercase());
    }

    let mut o = String::new();
    writeln!(
        o,
        "-- ====================================================================="
    )?;
    writeln!(
        o,
        "--  Kod Rujukan alamat: data sebenar daripada PROMIS (promis.kod)"
    )?;
    writeln!(
        o,
        "--  Negeri ({}), Bandar ({}), Poskod ({}).",
        negeri.len(),
        bandar.len(),
        poskod.len()
    )?;
    writeln!(
        o,
        "--  Dijana oleh `cargo run --example gen_promis_seed` — jangan edit manual."
    )?;
    writeln!(o, "--  kod negeri = kod PROMIS; kod bandar = id PROMIS;")?;
    writeln!(
        o,
        "--  kod poskod = '<kod bandar>-<poskod>' (sama seperti rekod yang dicipta admin)."
    )?;
    writeln!(
        o,
        "--  Negeri 98 (LUAR NEGARA) & 99 (TIADA MAKLUMAT) dan anak-anaknya tidak aktif."
    )?;
    writeln!(
        o,
        "-- =====================================================================\n"
    )?;

    // Buang data lama (seed contoh). Rujukan pengguna ke bandar/poskod menjadi NULL (FK SET NULL).
    writeln!(o, "DELETE FROM ref_poskod;\nDELETE FROM ref_mukim;\nDELETE FROM ref_daerah;\nDELETE FROM ref_bandar;\n")?;

    // Negeri: upsert (kekalkan rujukan pengguna sedia ada), kemudian buang negeri yang tiada dalam PROMIS
    writeln!(o, "INSERT INTO ref_negeri (kod, nama, is_active) VALUES")?;
    let rows: Vec<String> = negeri
        .iter()
        .map(|r| {
            let id: String = r.get("id");
            let aktif =
                r.get::<bool, _>("flag_aktif") && !NEGERI_TIDAK_AKTIF.contains(&id.as_str());
            format!(
                "  ({}, {}, {})",
                q(&neg_kod[&id]),
                q(&r.get::<String, _>("keterangan")),
                b(aktif)
            )
        })
        .collect();
    writeln!(o, "{}\nON CONFLICT (kod) DO UPDATE SET nama = EXCLUDED.nama, is_active = EXCLUDED.is_active;\n", rows.join(",\n"))?;
    let kods: Vec<String> = neg_kod.values().map(|k| q(k)).collect();
    writeln!(
        o,
        "DELETE FROM ref_negeri WHERE kod NOT IN ({});\n",
        kods.join(", ")
    )?;

    // Bandar
    let mut bandar_aktif = std::collections::HashMap::new();
    for chunk in bandar.chunks(300) {
        writeln!(
            o,
            "INSERT INTO ref_bandar (kod, negeri_kod, nama, is_active) VALUES"
        )?;
        let rows: Vec<String> = chunk
            .iter()
            .map(|r| {
                let id: String = r.get("id");
                let id_neg: String = r.get("id_negeri");
                let aktif = r.get::<bool, _>("flag_aktif")
                    && !NEGERI_TIDAK_AKTIF.contains(&id_neg.as_str());
                bandar_aktif.insert(id.clone(), aktif);
                format!(
                    "  ({}, {}, {}, {})",
                    q(&id),
                    q(&neg_kod[&id_neg]),
                    q(&r.get::<String, _>("keterangan")),
                    b(aktif)
                )
            })
            .collect();
        writeln!(o, "{};\n", rows.join(",\n"))?;
    }

    // Poskod
    for chunk in poskod.chunks(500) {
        writeln!(
            o,
            "INSERT INTO ref_poskod (kod, bandar_kod, poskod, is_active) VALUES"
        )?;
        let rows: Vec<String> = chunk
            .iter()
            .map(|r| {
                let id: String = r.get("id");
                let bid: String = r.get("id_bandar");
                let aktif =
                    r.get::<Option<bool>, _>("flag_aktif").unwrap_or(true) && bandar_aktif[&bid];
                format!(
                    "  ({}, {}, {}, {})",
                    q(&format!("{bid}-{id}")),
                    q(&bid),
                    q(&id),
                    b(aktif)
                )
            })
            .collect();
        writeln!(o, "{};\n", rows.join(",\n"))?;
    }

    let out = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/samara_core/migrations/20240101000014_kod_rujukan_promis.sql"
    );
    std::fs::write(out, o)?;
    println!(
        "Siap: {} negeri, {} bandar, {} poskod → {out}",
        negeri.len(),
        bandar.len(),
        poskod.len()
    );
    Ok(())
}
