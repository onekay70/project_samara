-- =====================================================================
--  KESELAMATAN :: lockout akaun + versi sesi
-- =====================================================================

-- Lockout selepas beberapa cubaan log masuk gagal
ALTER TABLE users
    ADD COLUMN failed_attempts INT         NOT NULL DEFAULT 0,
    ADD COLUMN locked_until    TIMESTAMPTZ;

-- Versi sesi: naikkan nilai ini untuk membatalkan SEMUA sesi sedia ada
-- pengguna (cth. selepas reset / tukar kata laluan).
ALTER TABLE users
    ADD COLUMN session_version INT NOT NULL DEFAULT 0;
