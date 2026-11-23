-- =====================================================================
--  INTEGRITI DATA :: no_kp unik (digit sahaja), status terhad
-- =====================================================================

-- 1. Normalkan no_kp sedia ada kepada digit sahaja (kosong → NULL)
UPDATE users
SET no_kp = NULLIF(regexp_replace(no_kp, '\D', '', 'g'), '')
WHERE no_kp IS NOT NULL;

-- 2. Indeks UNIQUE pada no_kp — hanya jika tiada duplikasi sedia ada
--    (jika ada, migration TIDAK gagal; selesaikan duplikasi secara manual
--     kemudian cipta indeks yang sama).
DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM users WHERE no_kp IS NOT NULL
        GROUP BY no_kp HAVING COUNT(*) > 1
    ) THEN
        RAISE NOTICE 'Duplikasi no_kp dijumpai — indeks unik uq_users_no_kp TIDAK dicipta.';
    ELSE
        CREATE UNIQUE INDEX IF NOT EXISTS uq_users_no_kp
            ON users (no_kp) WHERE no_kp IS NOT NULL;
    END IF;
END $$;

-- 3. Status pengguna terhad kepada nilai yang sah.
--    NOT VALID: kekang baris baharu/diubah, tanpa imbas data lama.
ALTER TABLE users
    ADD CONSTRAINT chk_users_status
    CHECK (status IN ('AKTIF', 'TIDAK_AKTIF')) NOT VALID;
