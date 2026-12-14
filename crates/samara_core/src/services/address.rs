//! Alamat pengguna berasaskan Kod Rujukan (Negeri > Bandar > Poskod), mengikut data PROMIS.

use serde::Deserialize;
use sqlx::PgPool;

use crate::error::AppError;

const MAX_ALAMAT: usize = 300;
const MAX_KOD: usize = 50;

/// Medan alamat daripada klien. Semua pilihan; di-`flatten` ke dalam payload.
#[derive(Debug, Default, Clone, Deserialize)]
pub struct AddressInput {
    #[serde(default)]
    pub alamat: Option<String>,
    #[serde(default)]
    pub negeri_kod: Option<String>,
    #[serde(default)]
    pub bandar_kod: Option<String>,
    /// Poskod ditaip pengguna (5 digit). Jika belum ada di bawah bandar yang dipilih,
    /// rekod `ref_poskod` baharu dicipta melalui [`ensure_poskod`].
    #[serde(default)]
    pub poskod: Option<String>,
    /// Dikira oleh [`validate`] (`{bandar_kod}-{poskod}`); tidak diterima daripada klien.
    #[serde(skip)]
    pub poskod_kod: Option<String>,
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Bersihkan (trim, kosong → None) dan semak panjang, tanpa akses DB.
fn normalize(a: &AddressInput) -> Result<AddressInput, AppError> {
    let out = AddressInput {
        alamat: clean(&a.alamat),
        negeri_kod: clean(&a.negeri_kod),
        bandar_kod: clean(&a.bandar_kod),
        poskod: clean(&a.poskod),
        poskod_kod: None,
    };
    if out
        .alamat
        .as_deref()
        .is_some_and(|s| s.chars().count() > MAX_ALAMAT)
    {
        return Err(AppError::BadRequest(format!(
            "Alamat terlalu panjang (maks {MAX_ALAMAT} aksara)."
        )));
    }
    if let Some(p) = out.poskod.as_deref() {
        if p.len() != 5 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return Err(AppError::BadRequest("Poskod mesti 5 digit.".into()));
        }
    }
    for k in [&out.negeri_kod, &out.bandar_kod] {
        if k.as_deref().is_some_and(|s| s.len() > MAX_KOD) {
            return Err(AppError::BadRequest("Kod rujukan tidak sah.".into()));
        }
    }
    Ok(out)
}

/// Sahkan alamat: negeri & bandar wujud, aktif dan sepadan hierarki; poskod berformat 5 digit
/// dan, jika sudah wujud di bawah bandar itu, mesti aktif. Poskod yang belum wujud TIDAK
/// dicipta di sini — panggil [`ensure_poskod`] sejurus sebelum menyimpan alamat.
/// Memulangkan nilai yang telah dibersihkan, dengan `poskod_kod` dikira.
pub async fn validate(db: &PgPool, input: &AddressInput) -> Result<AddressInput, AppError> {
    let mut a = normalize(input)?;

    // (label, jadual, lajur induk, kod) — nama jadual/lajur tetap dalam kod.
    let levels: [(&str, &str, &str, &Option<String>); 2] = [
        ("negeri", "ref_negeri", "", &a.negeri_kod),
        ("bandar", "ref_bandar", "negeri_kod", &a.bandar_kod),
    ];

    let mut parent: Option<&str> = None;
    let mut missing: Option<&str> = None;
    for (label, table, parent_col, code) in levels {
        let Some(code) = code.as_deref() else {
            missing.get_or_insert(label);
            continue;
        };
        if let Some(m) = missing {
            return Err(AppError::BadRequest(format!(
                "Sila pilih {m} sebelum {label}."
            )));
        }
        let ok: bool = if parent_col.is_empty() {
            sqlx::query_scalar(&format!(
                "SELECT EXISTS(SELECT 1 FROM {table} WHERE kod = $1 AND is_active = TRUE)"
            ))
            .bind(code)
            .fetch_one(db)
            .await?
        } else {
            sqlx::query_scalar(&format!(
                "SELECT EXISTS(SELECT 1 FROM {table} WHERE kod = $1 AND {parent_col} = $2 AND is_active = TRUE)"))
                .bind(code).bind(parent.unwrap_or("")).fetch_one(db).await?
        };
        if !ok {
            return Err(AppError::BadRequest(format!("Pilihan {label} tidak sah.")));
        }
        parent = Some(code);
    }

    if let Some(poskod) = a.poskod.clone() {
        if let Some(m) = missing {
            return Err(AppError::BadRequest(format!(
                "Sila pilih {m} sebelum poskod."
            )));
        }
        let kod = poskod_kod(a.bandar_kod.as_deref().unwrap_or(""), &poskod);
        let aktif: Option<bool> =
            sqlx::query_scalar("SELECT is_active FROM ref_poskod WHERE kod = $1")
                .bind(&kod)
                .fetch_optional(db)
                .await?;
        if aktif == Some(false) {
            return Err(AppError::BadRequest("Pilihan poskod tidak sah.".into()));
        }
        a.poskod_kod = Some(kod);
    }
    Ok(a)
}

/// Kod rujukan poskod: `{bandar_kod}-{poskod}` (sama seperti data PROMIS).
pub fn poskod_kod(bandar_kod: &str, poskod: &str) -> String {
    format!("{bandar_kod}-{poskod}")
}

/// Cipta rekod poskod di bawah bandar jika belum wujud (sumber = PENGGUNA).
/// Selamat daripada permintaan serentak (`ON CONFLICT DO NOTHING`) dan tidak mengubah
/// rekod sedia ada. Panggil dalam transaksi yang sama dengan penyimpanan alamat.
pub async fn ensure_poskod(tx: &mut sqlx::PgConnection, a: &AddressInput) -> Result<(), AppError> {
    if let (Some(kod), Some(bandar), Some(poskod)) = (
        a.poskod_kod.as_deref(),
        a.bandar_kod.as_deref(),
        a.poskod.as_deref(),
    ) {
        sqlx::query(
            "INSERT INTO ref_poskod (kod, bandar_kod, poskod, is_active, sumber)
             VALUES ($1, $2, $3, TRUE, 'PENGGUNA')
             ON CONFLICT (kod) DO NOTHING",
        )
        .bind(kod)
        .bind(bandar)
        .bind(poskod)
        .execute(tx)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_trims_and_empties() {
        let a = AddressInput {
            alamat: Some("  Jalan 1  ".into()),
            negeri_kod: Some("   ".into()),
            ..Default::default()
        };
        let n = normalize(&a).unwrap();
        assert_eq!(n.alamat.as_deref(), Some("Jalan 1"));
        assert!(n.negeri_kod.is_none());
    }

    #[test]
    fn normalize_rejects_long() {
        let a = AddressInput {
            alamat: Some("x".repeat(301)),
            ..Default::default()
        };
        assert!(normalize(&a).is_err());
        let b = AddressInput {
            negeri_kod: Some("K".repeat(51)),
            ..Default::default()
        };
        assert!(normalize(&b).is_err());
    }

    #[test]
    fn poskod_must_be_five_digits() {
        for bad in ["1234", "123456", "12a45", "１２３４５", "12 45", "-1234"] {
            let a = AddressInput {
                poskod: Some(bad.into()),
                ..Default::default()
            };
            assert!(normalize(&a).is_err(), "{bad:?} patut ditolak");
        }
        let a = AddressInput {
            poskod: Some(" 41000 ".into()),
            ..Default::default()
        };
        assert_eq!(normalize(&a).unwrap().poskod.as_deref(), Some("41000"));
        assert_eq!(poskod_kod("1016", "41000"), "1016-41000");
    }

    #[test]
    fn client_cannot_inject_poskod_kod() {
        let a: AddressInput =
            serde_json::from_str(r#"{"poskod_kod":"X-1","poskod":"41000"}"#).unwrap();
        assert!(a.poskod_kod.is_none());
    }
}
