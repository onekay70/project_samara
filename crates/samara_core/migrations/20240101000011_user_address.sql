-- =====================================================================
--  Alamat pengguna — dipautkan kepada Kod Rujukan (Negeri > Bandar >
--  Daerah > Mukim > Poskod). Semua medan pilihan; peringkat bawahan
--  hanya sah jika peringkat atasan dipilih (disahkan di aplikasi).
-- =====================================================================
ALTER TABLE users
    ADD COLUMN alamat      TEXT,
    ADD COLUMN negeri_kod  VARCHAR(10)  REFERENCES ref_negeri(kod)  ON DELETE SET NULL,
    ADD COLUMN bandar_kod  VARCHAR(20)  REFERENCES ref_bandar(kod)  ON DELETE SET NULL,
    ADD COLUMN daerah_kod  VARCHAR(30)  REFERENCES ref_daerah(kod)  ON DELETE SET NULL,
    ADD COLUMN mukim_kod   VARCHAR(40)  REFERENCES ref_mukim(kod)   ON DELETE SET NULL,
    ADD COLUMN poskod_kod  VARCHAR(50)  REFERENCES ref_poskod(kod)  ON DELETE SET NULL;

ALTER TABLE users
    ADD CONSTRAINT chk_users_alamat_len CHECK (alamat IS NULL OR char_length(alamat) <= 300);
