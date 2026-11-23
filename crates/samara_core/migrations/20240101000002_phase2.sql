-- Jadual rujukan peranan (untuk UI & audit)
CREATE TABLE roles (
    kod        user_role PRIMARY KEY,
    label      TEXT NOT NULL,
    keterangan TEXT,
    tahap      INT  NOT NULL DEFAULT 0
);

INSERT INTO roles (kod, label, keterangan, tahap) VALUES
    ('SUPER_ADMIN',     'Super Admin',     'Akses penuh sistem, urus semua pengguna', 100),
    ('PEGAWAI',         'Pegawai',         'Akses pentadbiran terhad',                 50),
    ('PENGGUNA_LUARAN', 'Pengguna Luaran', 'Pengguna awam portal',                     10)
ON CONFLICT (kod) DO NOTHING;

-- Trigger auto updated_at
CREATE OR REPLACE FUNCTION set_updated_at() RETURNS TRIGGER AS $$
BEGIN NEW.updated_at = NOW(); RETURN NEW; END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_users_updated_at ON users;
CREATE TRIGGER trg_users_updated_at
BEFORE UPDATE ON users
FOR EACH ROW EXECUTE FUNCTION set_updated_at();