-- =====================================================================
--  Hierarki alamat disesuaikan dengan PROMIS: Negeri > Bandar > Poskod
--  - Poskod kini anak kepada Bandar (bukan Mukim).
--  - Medan daerah_kod / mukim_kod dibuang daripada alamat pengguna.
--  - Jadual ref_daerah / ref_mukim dikekalkan (tidak lagi digunakan oleh alamat).
--  Data rujukan dimuatkan dalam migrasi berikutnya (data PROMIS).
-- =====================================================================

-- Alamat pengguna: buang peringkat daerah & mukim
ALTER TABLE users
    DROP COLUMN daerah_kod,
    DROP COLUMN mukim_kod;

-- Kod bandar PROMIS ada yang berupa UUID 32 aksara → lebarkan lajur kod bandar.
ALTER TABLE ref_bandar ALTER COLUMN kod        TYPE VARCHAR(40);
ALTER TABLE ref_daerah ALTER COLUMN bandar_kod TYPE VARCHAR(40);
ALTER TABLE users      ALTER COLUMN bandar_kod TYPE VARCHAR(40);

-- Poskod: induk = bandar. Kosongkan dahulu (data seed sahaja; rujukan pengguna jadi NULL).
DELETE FROM ref_poskod;
DROP INDEX IF EXISTS idx_ref_poskod_mukim;
ALTER TABLE ref_poskod
    DROP COLUMN mukim_kod,
    ADD COLUMN bandar_kod VARCHAR(40) NOT NULL REFERENCES ref_bandar(kod) ON DELETE CASCADE;
CREATE INDEX idx_ref_poskod_bandar ON ref_poskod(bandar_kod);
CREATE INDEX idx_ref_poskod_poskod ON ref_poskod(poskod);
