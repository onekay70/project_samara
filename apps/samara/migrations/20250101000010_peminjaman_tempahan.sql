-- Submodul Peminjaman: tempahan + kelulusan + jejak tindakan.

ALTER TABLE peminjaman DROP CONSTRAINT IF EXISTS peminjaman_status_check;
ALTER TABLE peminjaman
    ADD CONSTRAINT peminjaman_status_check
    CHECK (status IN (
        'TEMPAHAN', 'DILULUSKAN', 'DIPINJAM',
        'DIPULANGKAN', 'DIBATALKAN', 'DITOLAK'
    ));

ALTER TABLE peminjaman ALTER COLUMN status SET DEFAULT 'TEMPAHAN';

-- Satu tempahan/kelulusan terbuka sahaja per aset (aktif pinjam kekal di uq_peminjaman_aset_aktif)
CREATE UNIQUE INDEX IF NOT EXISTS uq_peminjaman_aset_tempah
    ON peminjaman (aset_id)
    WHERE status IN ('TEMPAHAN', 'DILULUSKAN');

CREATE TABLE IF NOT EXISTS peminjaman_tindakan (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    peminjaman_id    UUID NOT NULL REFERENCES peminjaman(id) ON DELETE CASCADE,
    oleh             UUID REFERENCES users(id) ON DELETE SET NULL,
    dari_status      TEXT,
    ke_status        TEXT NOT NULL,
    catatan          TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_peminjaman_tindakan_pinjam
    ON peminjaman_tindakan (peminjaman_id, created_at DESC);
