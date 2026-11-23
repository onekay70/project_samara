-- Modul domain: Peminjaman aset (rujuk inventori_aset)
CREATE TABLE IF NOT EXISTS peminjaman (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    aset_id             UUID         NOT NULL REFERENCES inventori_aset(id) ON DELETE RESTRICT,
    peminjam            TEXT         NOT NULL,
    jabatan             TEXT,
    tarikh_pinjam       DATE         NOT NULL DEFAULT CURRENT_DATE,
    tarikh_jangka_pulang DATE,
    tarikh_pulang       DATE,
    status              TEXT         NOT NULL DEFAULT 'DIPINJAM'
                        CHECK (status IN ('DIPINJAM', 'DIPULANGKAN', 'DIBATALKAN')),
    catatan             TEXT,
    created_by          UUID         REFERENCES users(id) ON DELETE SET NULL,
    created_at          TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

-- Satu pinjaman aktif sahaja per aset
CREATE UNIQUE INDEX IF NOT EXISTS uq_peminjaman_aset_aktif
    ON peminjaman (aset_id) WHERE status = 'DIPINJAM';

CREATE INDEX IF NOT EXISTS idx_peminjaman_status   ON peminjaman (status);
CREATE INDEX IF NOT EXISTS idx_peminjaman_peminjam ON peminjaman (peminjam);
CREATE INDEX IF NOT EXISTS idx_peminjaman_tarikh   ON peminjaman (tarikh_pinjam DESC);
