-- Polish modul Laporan: jenis + tempoh (bukan lagi stub kit semata).

ALTER TABLE laporan_rekod
    ADD COLUMN IF NOT EXISTS jenis  TEXT NOT NULL DEFAULT 'UMUM',
    ADD COLUMN IF NOT EXISTS tempoh TEXT;

DO $$
BEGIN
    ALTER TABLE laporan_rekod
        ADD CONSTRAINT laporan_rekod_jenis_check
        CHECK (jenis IN ('UMUM', 'BULANAN', 'TAHUNAN', 'ADHOC'));
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

CREATE INDEX IF NOT EXISTS idx_laporan_rekod_jenis ON laporan_rekod (jenis);
