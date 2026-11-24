-- Modul: Penyelenggaraan, Notis dalaman, Aduan, Dokumen + kebenaran roles.

-- ---------- Penyelenggaraan aset (dalaman) ----------
CREATE TABLE IF NOT EXISTS penyelenggaraan (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    aset_id       UUID REFERENCES inventori_aset(id) ON DELETE SET NULL,
    tajuk         TEXT NOT NULL,
    jenis         TEXT NOT NULL DEFAULT 'PEMBAIKAN'
                  CHECK (jenis IN ('PREVENTIF', 'PEMBAIKAN', 'PEMERIKSAAN')),
    status        TEXT NOT NULL DEFAULT 'DIRANCANG'
                  CHECK (status IN ('DIRANCANG', 'BERJALAN', 'SELESAI', 'DIBATALKAN')),
    tarikh_jadual DATE,
    tarikh_siap   DATE,
    kos           NUMERIC(12,2),
    catatan       TEXT,
    created_by    UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_selenggara_status ON penyelenggaraan (status);
CREATE INDEX IF NOT EXISTS idx_selenggara_aset   ON penyelenggaraan (aset_id);

-- ---------- Notis / pengumuman dalaman ----------
CREATE TABLE IF NOT EXISTS notis_dalaman (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tajuk          TEXT NOT NULL,
    kandungan      TEXT NOT NULL,
    prioriti       TEXT NOT NULL DEFAULT 'NORMAL'
                   CHECK (prioriti IN ('NORMAL', 'PENTING', 'SEGERA')),
    status         TEXT NOT NULL DEFAULT 'DRAF'
                   CHECK (status IN ('DRAF', 'DITERBITKAN', 'ARKIB')),
    created_by     UUID REFERENCES users(id) ON DELETE SET NULL,
    diterbit_pada  TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_notis_status ON notis_dalaman (status);

-- ---------- Aduan / permintaan (awam hantar, pegawai urus) ----------
CREATE TABLE IF NOT EXISTS aduan (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tajuk        TEXT NOT NULL,
    perihal      TEXT NOT NULL,
    kategori     TEXT NOT NULL DEFAULT 'LAIN'
                 CHECK (kategori IN ('ASET', 'PERKHIDMATAN', 'LAIN')),
    status       TEXT NOT NULL DEFAULT 'BARU'
                 CHECK (status IN ('BARU', 'SEDANG_DIPROSES', 'SELESAI', 'DITOLAK')),
    balasan      TEXT,
    created_by   UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    diurus_oleh  UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_aduan_status  ON aduan (status);
CREATE INDEX IF NOT EXISTS idx_aduan_pemohon ON aduan (created_by);

-- ---------- Dokumen / fail (metadata; skop DALAMAN vs AWAM) ----------
CREATE TABLE IF NOT EXISTS dokumen (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tajuk       TEXT NOT NULL,
    keterangan  TEXT,
    fail_nama   TEXT,
    fail_url    TEXT,
    skop        TEXT NOT NULL DEFAULT 'DALAMAN'
                CHECK (skop IN ('DALAMAN', 'AWAM')),
    status      TEXT NOT NULL DEFAULT 'DRAF'
                CHECK (status IN ('DRAF', 'AKTIF', 'ARKIB')),
    created_by  UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_dokumen_skop   ON dokumen (skop);
CREATE INDEX IF NOT EXISTS idx_dokumen_status ON dokumen (status);

-- PEGAWAI (dalaman): urus keempat-empat modul
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY[
                'penyelenggaraan.lihat', 'penyelenggaraan.urus',
                'notis.lihat', 'notis.urus',
                'aduan.lihat', 'aduan.urus',
                'dokumen.lihat', 'dokumen.urus'
            ]
        )
    )
)
WHERE kod = 'PEGAWAI';

-- PENGGUNA_LUARAN (awam): hantar/lihat aduan sendiri + baca dokumen awam
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY[
                'aduan.lihat', 'aduan.hantar',
                'dokumen.lihat'
            ]
        )
    )
)
WHERE kod = 'PENGGUNA_LUARAN';
