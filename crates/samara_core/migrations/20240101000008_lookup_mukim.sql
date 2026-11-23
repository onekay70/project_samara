-- =====================================================================
--  KOD RUJUKAN — Hierarki Baharu: Negeri > Bandar > Daerah > Mukim > Poskod
--  + add ref_mukim
-- =====================================================================

-- Drop lama (data seed sahaja, boleh reset)
DROP TABLE IF EXISTS ref_poskod CASCADE;
DROP TABLE IF EXISTS ref_bandar CASCADE;
DROP TABLE IF EXISTS ref_daerah CASCADE;
DROP TABLE IF EXISTS ref_negeri CASCADE;

-- ---------- NEGERI (top) ----------
CREATE TABLE ref_negeri (
    kod         VARCHAR(10)  PRIMARY KEY,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

-- ---------- BANDAR (child of Negeri) ----------
CREATE TABLE ref_bandar (
    kod         VARCHAR(20)  PRIMARY KEY,
    negeri_kod  VARCHAR(10)  NOT NULL REFERENCES ref_negeri(kod) ON DELETE CASCADE,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_bandar_negeri ON ref_bandar(negeri_kod);

-- ---------- DAERAH (child of Bandar) ----------
CREATE TABLE ref_daerah (
    kod         VARCHAR(30)  PRIMARY KEY,
    bandar_kod  VARCHAR(20)  NOT NULL REFERENCES ref_bandar(kod) ON DELETE CASCADE,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_daerah_bandar ON ref_daerah(bandar_kod);

-- ---------- MUKIM (child of Daerah) ----------
CREATE TABLE ref_mukim (
    kod         VARCHAR(40)  PRIMARY KEY,
    daerah_kod  VARCHAR(30)  NOT NULL REFERENCES ref_daerah(kod) ON DELETE CASCADE,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_mukim_daerah ON ref_mukim(daerah_kod);

-- ---------- POSKOD (child of Mukim) ----------
CREATE TABLE ref_poskod (
    kod         VARCHAR(50)  PRIMARY KEY,
    mukim_kod   VARCHAR(40)  NOT NULL REFERENCES ref_mukim(kod) ON DELETE CASCADE,
    poskod      VARCHAR(10)  NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_poskod_mukim ON ref_poskod(mukim_kod);

-- ---------- Seed ----------
INSERT INTO ref_negeri (kod, nama) VALUES
  ('JHR','Johor'),('KDH','Kedah'),('KTN','Kelantan'),('MLK','Melaka'),
  ('NSN','Negeri Sembilan'),('PHG','Pahang'),('PRK','Perak'),('PLS','Perlis'),
  ('PNG','Pulau Pinang'),('SBH','Sabah'),('SWK','Sarawak'),('SGR','Selangor'),
  ('TRG','Terengganu'),('KUL','Kuala Lumpur'),('LBN','Labuan'),('PJY','Putrajaya');

INSERT INTO ref_bandar (kod, negeri_kod, nama) VALUES
  ('SGR-PJ','SGR','Petaling Jaya'),
  ('SGR-SJ','SGR','Subang Jaya'),
  ('SGR-KL','SGR','Klang'),
  ('KUL-BL','KUL','Bukit Bintang');

INSERT INTO ref_daerah (kod, bandar_kod, nama) VALUES
  ('SGR-PJ-DM','SGR-PJ','Damansara'),
  ('SGR-PJ-SS','SGR-PJ','SS2'),
  ('SGR-SJ-USJ','SGR-SJ','USJ');

INSERT INTO ref_mukim (kod, daerah_kod, nama) VALUES
  ('SGR-PJ-DM-M1','SGR-PJ-DM','Mukim Damansara Utama'),
  ('SGR-PJ-DM-M2','SGR-PJ-DM','Mukim Damansara Jaya'),
  ('SGR-PJ-SS-M1','SGR-PJ-SS','Mukim SS2 Utara');

INSERT INTO ref_poskod (kod, mukim_kod, poskod) VALUES
  ('SGR-PJ-DM-M1-47400','SGR-PJ-DM-M1','47400'),
  ('SGR-PJ-DM-M2-47400','SGR-PJ-DM-M2','47400'),
  ('SGR-PJ-SS-M1-47300','SGR-PJ-SS-M1','47300');

-- ---------- Update sys_menus ----------
-- Update parent Kod Rujukan
UPDATE sys_menus SET icon = '🗂️', sort_order = 60 WHERE url = '/admin/lookup';

-- Tambah anak MUKIM
WITH p AS (SELECT id FROM sys_menus WHERE url = '/admin/lookup' LIMIT 1)
INSERT INTO sys_menus (title, url, icon, parent_id, role_permissions, sort_order)
SELECT 'Mukim', '/admin/lookup/mukim', '🏘️', p.id,
       ARRAY['SUPER_ADMIN']::user_role[], 63
FROM p
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/lookup/mukim');

-- Kemaskini urutan supaya konsisten
UPDATE sys_menus SET sort_order = 61 WHERE url = '/admin/lookup/negeri';
UPDATE sys_menus SET sort_order = 62 WHERE url = '/admin/lookup/bandar';
UPDATE sys_menus SET sort_order = 63 WHERE url = '/admin/lookup/daerah';
UPDATE sys_menus SET sort_order = 64 WHERE url = '/admin/lookup/mukim';
UPDATE sys_menus SET sort_order = 65 WHERE url = '/admin/lookup/poskod';