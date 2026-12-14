//! Muat rahsia dari env atau fail Docker secrets (`NAME_FILE` → `/run/secrets/…`).

use std::path::Path;

/// Baca `NAME_FILE` (trim) dahulu, kemudian `NAME`.
/// Fail kosong / tiada → cuba env; kedua-dua tiada → `None`.
pub fn env_or_file(name: &str) -> Option<String> {
    let file_key = format!("{name}_FILE");
    if let Ok(path) = std::env::var(&file_key) {
        let path = path.trim();
        if !path.is_empty() {
            match std::fs::read_to_string(Path::new(path)) {
                Ok(s) => {
                    let t = s.trim_end_matches(['\r', '\n']).trim();
                    if !t.is_empty() {
                        return Some(t.to_string());
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        key = %file_key,
                        path,
                        error = %e,
                        "Gagal baca fail rahsia — cuba env {name}"
                    );
                }
            }
        }
    }
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Sama seperti [`env_or_file`], tetapi pulangkan `Err` jika wajib dan tiada.
pub fn require_env_or_file(name: &str) -> Result<String, String> {
    env_or_file(name).ok_or_else(|| format!("{name} (atau {name}_FILE) wajib"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn prefers_file_over_env() {
        let dir = std::env::temp_dir().join(format!("samara-sec-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("secret");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            writeln!(f, "from-file\n").unwrap();
        }
        std::env::set_var("SAMARA_TEST_SECRET", "from-env");
        std::env::set_var("SAMARA_TEST_SECRET_FILE", path.to_str().unwrap());
        assert_eq!(
            env_or_file("SAMARA_TEST_SECRET").as_deref(),
            Some("from-file")
        );
        std::env::remove_var("SAMARA_TEST_SECRET");
        std::env::remove_var("SAMARA_TEST_SECRET_FILE");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn falls_back_to_env() {
        std::env::remove_var("SAMARA_TEST_SECRET2_FILE");
        std::env::set_var("SAMARA_TEST_SECRET2", "env-only");
        assert_eq!(
            env_or_file("SAMARA_TEST_SECRET2").as_deref(),
            Some("env-only")
        );
        std::env::remove_var("SAMARA_TEST_SECRET2");
    }
}
