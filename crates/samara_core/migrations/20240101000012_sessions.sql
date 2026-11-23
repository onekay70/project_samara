-- =====================================================================
--  Sesi dalam pangkalan data (menggantikan MemoryStore)
--  `id` = hex(SHA-256(ID sesi)) — ID sebenar tidak disimpan.
-- =====================================================================
CREATE TABLE sessions (
    id          TEXT        PRIMARY KEY,
    data        JSONB       NOT NULL,
    expiry_date TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_sessions_expiry ON sessions (expiry_date);
