-- TOTP MFA (Fasa B) — Super Admin enroll; semakan semasa login jika diaktifkan.

ALTER TABLE users
    ADD COLUMN IF NOT EXISTS totp_secret  TEXT,
    ADD COLUMN IF NOT EXISTS totp_enabled BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS idx_users_totp_enabled
    ON users (totp_enabled)
    WHERE totp_enabled = TRUE;
