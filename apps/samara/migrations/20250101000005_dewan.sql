-- Kit modul_domain — rename fail + ganti dewan → nama_anda sebelum migrate.
-- Juga kemas kini timestamp supaya selepas migrasi sedia ada.

CREATE TABLE IF NOT EXISTS dewan_rekod (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kod         VARCHAR(40)  NOT NULL,
    nama        TEXT         NOT NULL,
    status      TEXT         NOT NULL DEFAULT 'AKTIF'
                CHECK (status IN ('AKTIF', 'TIDAK_AKTIF', 'ARKIB')),
    catatan     TEXT,
    created_by  UUID         REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    CONSTRAINT dewan_rekod_kod_unique UNIQUE (kod)
);

CREATE INDEX IF NOT EXISTS idx_dewan_rekod_nama   ON dewan_rekod (nama);
CREATE INDEX IF NOT EXISTS idx_dewan_rekod_status ON dewan_rekod (status);

-- Kebenaran domain untuk PEGAWAI (SUPER_ADMIN kekal '*')
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY['dewan.lihat', 'dewan.urus']
        )
    )
)
WHERE kod = 'PEGAWAI';
