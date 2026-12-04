-- Insiden keselamatan / PDPA — daftar prosedur jabatan (bukan automasi pemakluman subjek).
CREATE TABLE IF NOT EXISTS security_incidents (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kod                 TEXT NOT NULL UNIQUE,
    tajuk               TEXT NOT NULL,
    keterangan          TEXT NOT NULL DEFAULT '',
    kategori            TEXT NOT NULL
                        CHECK (kategori IN ('PDPA_BREACH','AKSES_TIDAK_SAH','HILANG_DATA','LAIN')),
    tahap               TEXT NOT NULL DEFAULT 'SEDERHANA'
                        CHECK (tahap IN ('RENDAH','SEDERHANA','TINGGI','KRITIKAL')),
    status              TEXT NOT NULL DEFAULT 'DILAPOR'
                        CHECK (status IN ('DILAPOR','SIASATAN','DIKONTAIN','DIPERAKU','DITUTUP')),
    dikesan_pada        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    dilapor_oleh        UUID REFERENCES users(id) ON DELETE SET NULL,
    data_terjejas       TEXT,
    bilangan_subjek     INT,
    pdp_dimaklum_pada   TIMESTAMPTZ,
    subjek_dimaklum_pada TIMESTAMPTZ,
    tindakan_pembetulan TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_security_incidents_status
    ON security_incidents (status, dikesan_pada DESC);

CREATE TABLE IF NOT EXISTS security_incident_events (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    incident_id  UUID NOT NULL REFERENCES security_incidents(id) ON DELETE CASCADE,
    oleh         UUID REFERENCES users(id) ON DELETE SET NULL,
    nota         TEXT NOT NULL,
    status_baru  TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_security_incident_events_inc
    ON security_incident_events (incident_id, created_at);
