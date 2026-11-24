-- Submodul Aduan: lampiran + jejak kelulusan ringkas.

ALTER TABLE aduan
    ADD COLUMN IF NOT EXISTS lampiran_nama TEXT,
    ADD COLUMN IF NOT EXISTS lampiran_url  TEXT;

CREATE TABLE IF NOT EXISTS aduan_tindakan (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    aduan_id    UUID NOT NULL REFERENCES aduan(id) ON DELETE CASCADE,
    oleh        UUID REFERENCES users(id) ON DELETE SET NULL,
    dari_status TEXT,
    ke_status   TEXT NOT NULL,
    catatan     TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_aduan_tindakan_aduan ON aduan_tindakan (aduan_id, created_at DESC);
