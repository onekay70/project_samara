use rand::{seq::SliceRandom, Rng};

use crate::error::AppError;

/// Jana kata laluan rawak yang selamat (12 aksara):
/// dijamin ada 1 huruf besar, 1 kecil, 1 digit, 1 simbol.
pub fn generate_password() -> String {
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ"; // tiada I, O
    const LOWER: &[u8] = b"abcdefghjkmnpqrstuvwxyz"; // tiada l, o
    const DIGIT: &[u8] = b"23456789"; // tiada 0, 1
    const SYM: &[u8] = b"!@#$%&*?";

    let mut rng = rand::thread_rng();
    let mut out: Vec<char> = vec![
        UPPER[rng.gen_range(0..UPPER.len())] as char,
        LOWER[rng.gen_range(0..LOWER.len())] as char,
        DIGIT[rng.gen_range(0..DIGIT.len())] as char,
        SYM[rng.gen_range(0..SYM.len())] as char,
    ];

    let all: Vec<u8> = [UPPER, LOWER, DIGIT, SYM].concat();
    for _ in 0..8 {
        out.push(all[rng.gen_range(0..all.len())] as char);
    }
    out.shuffle(&mut rng);
    out.into_iter().collect()
}

/// Skor ringkas kekuatan kata laluan (0–6) — diagnostik.
pub fn strength_score(pw: &str) -> u8 {
    let mut score = 0u8;
    if pw.len() >= 8 {
        score += 1;
    }
    if pw.len() >= 12 {
        score += 1;
    }
    if pw.chars().any(|c| c.is_ascii_uppercase()) {
        score += 1;
    }
    if pw.chars().any(|c| c.is_ascii_lowercase()) {
        score += 1;
    }
    if pw.chars().any(|c| c.is_ascii_digit()) {
        score += 1;
    }
    if pw.chars().any(|c| !c.is_alphanumeric()) {
        score += 1;
    }
    score
}

/// Polisi Fasa B: min 12 aksara + huruf besar + kecil + digit + simbol.
pub fn password_meets_policy(pw: &str) -> Result<(), AppError> {
    if pw.len() < 12 {
        return Err(AppError::BadRequest(
            "Kata laluan mesti sekurang-kurangnya 12 aksara.".into(),
        ));
    }
    let upper = pw.chars().any(|c| c.is_ascii_uppercase());
    let lower = pw.chars().any(|c| c.is_ascii_lowercase());
    let digit = pw.chars().any(|c| c.is_ascii_digit());
    let symbol = pw.chars().any(|c| !c.is_alphanumeric());
    if !(upper && lower && digit && symbol) {
        return Err(AppError::BadRequest(
            "Kata laluan mesti menggabung huruf besar, huruf kecil, digit, dan simbol.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_rejects_weak() {
        assert!(password_meets_policy("Password").is_err());
        assert!(password_meets_policy("Password1").is_err()); // tiada simbol + <12
        assert!(password_meets_policy("password1!aaa").is_err()); // tiada besar
        assert!(password_meets_policy("Admin@12345").is_err()); // 11 aksara
    }

    #[test]
    fn policy_accepts_strong() {
        assert!(password_meets_policy("Admin@123456").is_ok());
        assert!(password_meets_policy("Ujian#Kukuh2026!").is_ok());
    }
}
