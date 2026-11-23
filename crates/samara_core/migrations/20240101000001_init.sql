CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TYPE user_role AS ENUM ('SUPER_ADMIN', 'PEGAWAI', 'PENGGUNA_LUARAN');

CREATE TABLE users (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    nama_penuh       TEXT NOT NULL,
    emel             TEXT NOT NULL UNIQUE,
    no_telefon       TEXT,
    no_kp            TEXT,
    jabatan          TEXT,
    kata_laluan_hash TEXT NOT NULL,
    role             user_role NOT NULL DEFAULT 'PENGGUNA_LUARAN',
    status           TEXT      NOT NULL DEFAULT 'AKTIF',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_users_role       ON users(role);
CREATE INDEX idx_users_created_at ON users(created_at DESC);
CREATE INDEX idx_users_nama       ON users USING gin (nama_penuh gin_trgm_ops);