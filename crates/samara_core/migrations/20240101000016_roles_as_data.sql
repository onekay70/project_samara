-- =====================================================================
--  Peranan sebagai DATA (bukan enum Postgres)
--  - Setiap aplikasi yang menggunakan enjin boleh menambah peranan sendiri
--    dengan INSERT ke `roles` (migrasi aplikasi) tanpa menyentuh kod enjin.
--  - Kebenaran: setiap peranan ada senarai `kebenaran` (teks). '*' = semua.
--  - `users.role` (legacy) dibuang; peranan utama = peranan bertahap tertinggi.
-- =====================================================================

-- 1. Pastikan setiap pengguna ada rekod dalam user_roles sebelum users.role dibuang
INSERT INTO user_roles (user_id, role_kod)
SELECT id, role FROM users
ON CONFLICT DO NOTHING;

-- 2. Tukar semua lajur berjenis enum kepada teks
ALTER TABLE sys_menus ALTER COLUMN role_permissions DROP DEFAULT;
ALTER TABLE sys_menus ALTER COLUMN role_permissions TYPE TEXT[] USING role_permissions::text[];
ALTER TABLE sys_menus ALTER COLUMN role_permissions SET DEFAULT '{}';

ALTER TABLE roles      ALTER COLUMN kod      TYPE VARCHAR(40) USING kod::text;
ALTER TABLE user_roles ALTER COLUMN role_kod TYPE VARCHAR(40) USING role_kod::text;

DROP INDEX IF EXISTS idx_users_role;
ALTER TABLE users DROP COLUMN role;
DROP TYPE user_role;

-- 3. Lajur baharu pada roles
ALTER TABLE roles
    ADD COLUMN is_system  BOOLEAN NOT NULL DEFAULT FALSE,   -- peranan teras: tidak boleh dipadam
    ADD COLUMN is_default BOOLEAN NOT NULL DEFAULT FALSE,   -- peranan untuk pendaftaran awam
    ADD COLUMN kebenaran  TEXT[]  NOT NULL DEFAULT '{}',
    ADD CONSTRAINT roles_kod_format CHECK (kod ~ '^[A-Z][A-Z0-9_]{1,39}$');

-- Hanya satu peranan lalai pendaftaran
CREATE UNIQUE INDEX uq_roles_default ON roles ((TRUE)) WHERE is_default;

UPDATE roles SET is_system = TRUE, kebenaran = ARRAY['*']             WHERE kod = 'SUPER_ADMIN';
UPDATE roles SET is_system = TRUE, kebenaran = ARRAY['admin.akses']   WHERE kod = 'PEGAWAI';
UPDATE roles SET is_system = TRUE, is_default = TRUE                  WHERE kod = 'PENGGUNA_LUARAN';

-- 4. Integriti: peranan yang masih digunakan tidak boleh dipadam
ALTER TABLE user_roles
    ADD CONSTRAINT fk_user_roles_role
    FOREIGN KEY (role_kod) REFERENCES roles(kod) ON UPDATE CASCADE ON DELETE RESTRICT;
CREATE INDEX idx_user_roles_role ON user_roles(role_kod);
