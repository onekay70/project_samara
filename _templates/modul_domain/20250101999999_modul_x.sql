-- Kit modul_domain — rename fail + ganti modul_x → nama_anda sebelum migrate.
-- Juga kemas kini timestamp supaya selepas migrasi sedia ada.

CREATE TABLE IF NOT EXISTS modul_x_rekod (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kod         VARCHAR(40)  NOT NULL,
    nama        TEXT         NOT NULL,
    status      TEXT         NOT NULL DEFAULT 'AKTIF'
                CHECK (status IN ('AKTIF', 'TIDAK_AKTIF', 'ARKIB')),
    catatan     TEXT,
    created_by  UUID         REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    CONSTRAINT modul_x_rekod_kod_unique UNIQUE (kod)
);

CREATE INDEX IF NOT EXISTS idx_modul_x_rekod_nama   ON modul_x_rekod (nama);
CREATE INDEX IF NOT EXISTS idx_modul_x_rekod_status ON modul_x_rekod (status);

-- Kebenaran domain untuk PEGAWAI (SUPER_ADMIN kekal '*')
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY['modul_x.lihat', 'modul_x.urus']
        )
    )
)
WHERE kod = 'PEGAWAI';
