//! Simpanan lampiran modul registry (disk tempatan).

use std::path::{Path, PathBuf};

use uuid::Uuid;

/// Saiz maksimum fail (5 MiB).
pub const MAX_BYTES: usize = 5 * 1024 * 1024;

const ALLOWED_EXT: &[&str] = &["pdf", "png", "jpg", "jpeg", "webp", "txt"];

/// Root upload: `UPLOAD_DIR` atau `data/uploads`.
pub fn root_dir() -> PathBuf {
    std::env::var("UPLOAD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/uploads"))
}

pub fn module_dir(kod: &str) -> PathBuf {
    root_dir().join("registry").join(kod)
}

/// Folder fail modul dokumen (bukan registry).
pub fn dokumen_dir() -> PathBuf {
    root_dir().join("dokumen")
}

pub fn validate_stored_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 220 {
        return Err("nama fail tidak sah".into());
    }
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err("nama fail tidak sah".into());
    }
    let (stem, ext) = name
        .rsplit_once('.')
        .ok_or_else(|| "extensi fail diperlukan".to_string())?;
    if !ALLOWED_EXT.contains(&ext.to_ascii_lowercase().as_str()) {
        return Err(format!(
            "extensi .{ext} tidak dibenarkan (guna: {})",
            ALLOWED_EXT.join(", ")
        ));
    }
    let uuid_part = stem.split('_').next().unwrap_or("");
    if Uuid::parse_str(uuid_part).is_err() {
        return Err("nama fail mesti daripada muat naik sistem".into());
    }
    Ok(())
}

pub fn sanitize_original_name(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("fail");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(100)
        .collect();
    if cleaned.is_empty() {
        "fail".into()
    } else {
        cleaned
    }
}

pub fn extension_ok(name: &str) -> Result<String, String> {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !ALLOWED_EXT.iter().any(|a| *a == ext) {
        return Err(format!(
            "extensi tidak dibenarkan (guna: {})",
            ALLOWED_EXT.join(", ")
        ));
    }
    Ok(ext)
}

/// Semak magic bytes sepadan dengan extensi yang diisytiharkan.
pub fn sniff_matches_ext(bytes: &[u8], ext: &str) -> Result<(), String> {
    let ext = ext.to_ascii_lowercase();
    match ext.as_str() {
        "png" => {
            if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
                Ok(())
            } else {
                Err("kandungan bukan PNG sah".into())
            }
        }
        "jpg" | "jpeg" => {
            if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                Ok(())
            } else {
                Err("kandungan bukan JPEG sah".into())
            }
        }
        "webp" => {
            if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
                Ok(())
            } else {
                Err("kandungan bukan WEBP sah".into())
            }
        }
        "pdf" => {
            if bytes.starts_with(b"%PDF-") {
                Ok(())
            } else {
                Err("kandungan bukan PDF sah".into())
            }
        }
        "txt" => {
            // Tolak null byte / binary jelas.
            if bytes.contains(&0) {
                return Err("fail teks tidak boleh mengandungi null byte".into());
            }
            Ok(())
        }
        _ => Err("extensi tidak disokong".into()),
    }
}

/// Tulis bytes; pulangkan nama tersimpan `uuid_asal.ext`.
pub async fn save_registry_file(
    kod: &str,
    original_name: &str,
    bytes: &[u8],
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("fail kosong".into());
    }
    if bytes.len() > MAX_BYTES {
        return Err(format!("fail melebihi {} bait", MAX_BYTES));
    }
    let ext = extension_ok(original_name)?;
    sniff_matches_ext(bytes, &ext)?;
    let safe = sanitize_original_name(original_name);
    let stem = safe.rsplit_once('.').map(|(s, _)| s).unwrap_or(&safe);
    let stored = format!("{}_{}.{}", Uuid::new_v4(), stem, ext);

    let dir = module_dir(kod);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("gagal cipta folder upload: {e}"))?;
    let path = dir.join(&stored);
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|e| format!("gagal simpan fail: {e}"))?;
    Ok(stored)
}

pub fn absolute_path(kod: &str, stored: &str) -> Result<PathBuf, String> {
    validate_stored_name(stored)?;
    Ok(module_dir(kod).join(stored))
}

pub fn display_name(stored: &str) -> String {
    stored
        .split_once('_')
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_else(|| stored.to_string())
}

/// Padam fail disk jika wujud (abaikan ralat tiada fail).
pub async fn delete_stored(kod: &str, stored: &str) {
    if validate_stored_name(stored).is_err() {
        return;
    }
    let path = module_dir(kod).join(stored);
    let _ = tokio::fs::remove_file(path).await;
}

/// Tulis fail dokumen; pulangkan nama tersimpan `uuid_asal.ext`.
pub async fn save_dokumen_file(original_name: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("fail kosong".into());
    }
    if bytes.len() > MAX_BYTES {
        return Err(format!("fail melebihi {} bait", MAX_BYTES));
    }
    let ext = extension_ok(original_name)?;
    sniff_matches_ext(bytes, &ext)?;
    let safe = sanitize_original_name(original_name);
    let stem = safe.rsplit_once('.').map(|(s, _)| s).unwrap_or(&safe);
    let stored = format!("{}_{}.{}", Uuid::new_v4(), stem, ext);

    let dir = dokumen_dir();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("gagal cipta folder upload: {e}"))?;
    let path = dir.join(&stored);
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|e| format!("gagal simpan fail: {e}"))?;
    Ok(stored)
}

pub fn dokumen_absolute_path(stored: &str) -> Result<PathBuf, String> {
    validate_stored_name(stored)?;
    Ok(dokumen_dir().join(stored))
}

pub async fn delete_dokumen_stored(stored: &str) {
    if validate_stored_name(stored).is_err() {
        return;
    }
    let path = dokumen_dir().join(stored);
    let _ = tokio::fs::remove_file(path).await;
}

/// True jika nilai nampak seperti nama fail tersimpan sistem.
pub fn looks_like_stored(name: &str) -> bool {
    validate_stored_name(name).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_pdf_ok() {
        sniff_matches_ext(b"%PDF-1.4 fake", "pdf").unwrap();
    }

    #[test]
    fn sniff_png_reject_mismatch() {
        assert!(sniff_matches_ext(b"not a png", "png").is_err());
    }

    #[test]
    fn sniff_txt_reject_null() {
        assert!(sniff_matches_ext(b"a\0b", "txt").is_err());
    }
}
