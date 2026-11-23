-- Asal rekod poskod: 'PROMIS' (import) atau 'PENGGUNA' (dicipta automatik semasa
-- pendaftaran/kemaskini profil bila poskod belum wujud di bawah bandar). Membolehkan
-- admin menyemak/menyahaktifkan rekod yang dimasukkan pengguna.
ALTER TABLE ref_poskod
    ADD COLUMN sumber VARCHAR(10) NOT NULL DEFAULT 'PROMIS'
    CHECK (sumber IN ('PROMIS', 'PENGGUNA'));
