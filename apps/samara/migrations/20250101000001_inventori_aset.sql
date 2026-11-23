-- Modul domain: Inventori / Aset (skema milik apps/samara, bukan enjin)
CREATE TABLE IF NOT EXISTS inventori_aset (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kod         VARCHAR(40)  NOT NULL,
    nama        TEXT         NOT NULL,
    kategori    TEXT,
    lokasi      TEXT,
    status      TEXT         NOT NULL DEFAULT 'AKTIF'
                CHECK (status IN ('AKTIF', 'ROSAK', 'LUPUS', 'DIPINJAM')),
    kuantiti    INT          NOT NULL DEFAULT 1 CHECK (kuantiti >= 0),
    catatan     TEXT,
    created_by  UUID         REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW(),
    CONSTRAINT inventori_aset_kod_unique UNIQUE (kod)
);

CREATE INDEX IF NOT EXISTS idx_inventori_aset_nama   ON inventori_aset (nama);
CREATE INDEX IF NOT EXISTS idx_inventori_aset_status ON inventori_aset (status);
CREATE INDEX IF NOT EXISTS idx_inventori_aset_kat    ON inventori_aset (kategori);
