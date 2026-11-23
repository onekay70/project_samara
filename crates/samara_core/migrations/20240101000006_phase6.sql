-- =====================================================================
--  FASA 6 :: LOOKUP, MULTI-ROLE, DYNAMIC MENU, PORTAL CMS
-- =====================================================================

-- ---------- 1. KOD RUJUKAN (LOOKUP CODES) ----------
CREATE TABLE ref_negeri (
    kod         VARCHAR(10)  PRIMARY KEY,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);

CREATE TABLE ref_daerah (
    kod         VARCHAR(20)  PRIMARY KEY,
    negeri_kod  VARCHAR(10)  NOT NULL REFERENCES ref_negeri(kod) ON DELETE CASCADE,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_daerah_negeri ON ref_daerah(negeri_kod);

CREATE TABLE ref_bandar (
    kod         VARCHAR(20)  PRIMARY KEY,
    daerah_kod  VARCHAR(20)  NOT NULL REFERENCES ref_daerah(kod) ON DELETE CASCADE,
    nama        VARCHAR(100) NOT NULL,
    is_active   BOOLEAN      NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ  NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_bandar_daerah ON ref_bandar(daerah_kod);

CREATE TABLE ref_poskod (
    kod          VARCHAR(30) PRIMARY KEY,   -- ← cukup untuk 'SGR-PJ-SS2-47300'
    bandar_kod   VARCHAR(20) NOT NULL REFERENCES ref_bandar(kod) ON DELETE CASCADE,
    poskod       VARCHAR(10) NOT NULL,
    is_active    BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_ref_poskod_bandar ON ref_poskod(bandar_kod);

-- Seed contoh (Negeri & Daerah)
INSERT INTO ref_negeri (kod, nama) VALUES
  ('JHR', 'Johor'), ('KDH', 'Kedah'), ('KTN', 'Kelantan'),
  ('MLK', 'Melaka'), ('NSN', 'Negeri Sembilan'), ('PHG', 'Pahang'),
  ('PRK', 'Perak'), ('PLS', 'Perlis'), ('PNG', 'Pulau Pinang'),
  ('SBH', 'Sabah'), ('SWK', 'Sarawak'), ('SGR', 'Selangor'),
  ('TRG', 'Terengganu'), ('KUL', 'Kuala Lumpur'), ('LBN', 'Labuan'),
  ('PJY', 'Putrajaya')
ON CONFLICT (kod) DO NOTHING;

INSERT INTO ref_daerah (kod, negeri_kod, nama) VALUES
  ('SGR-PJ',  'SGR', 'Petaling Jaya'),
  ('SGR-SJ',  'SGR', 'Subang Jaya'),
  ('SGR-KL',  'SGR', 'Klang'),
  ('SGR-SH',  'SGR', 'Shah Alam'),
  ('KUL-BL',  'KUL', 'Bukit Bintang'),
  ('KUL-CH',  'KUL', 'Cheras')
ON CONFLICT (kod) DO NOTHING;

INSERT INTO ref_bandar (kod, daerah_kod, nama) VALUES
  ('SGR-PJ-SS2', 'SGR-PJ', 'SS2'),
  ('SGR-PJ-DM',  'SGR-PJ', 'Damansara'),
  ('SGR-SJ-USJ', 'SGR-SJ', 'USJ')
ON CONFLICT (kod) DO NOTHING;

INSERT INTO ref_poskod (kod, bandar_kod, poskod) VALUES
  ('SGR-PJ-SS2-47300', 'SGR-PJ-SS2', '47300'),
  ('SGR-PJ-DM-50490',  'SGR-PJ-DM',  '50490')
ON CONFLICT (kod) DO NOTHING;

-- ---------- 2. MULTI-ROLE (Many-to-Many) ----------
CREATE TABLE user_roles (
    user_id   UUID      NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_kod  user_role NOT NULL,
    assigned_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, role_kod)
);

-- Migrasi data sedia ada (user.role → user_roles)
INSERT INTO user_roles (user_id, role_kod)
SELECT id, role FROM users
ON CONFLICT DO NOTHING;

-- Tandakan `users.role` sebagai legacy (kekal untuk backward-compat)
COMMENT ON COLUMN users.role IS 'Legacy — guna user_roles untuk RBAC penuh';

-- ---------- 3. SYS MENUS (Dynamic Sidebar) ----------
CREATE TABLE sys_menus (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    title            TEXT        NOT NULL,
    url              TEXT        NOT NULL,
    icon             TEXT,                          -- emoji atau nama SVG
    parent_id        UUID        REFERENCES sys_menus(id) ON DELETE CASCADE,
    role_permissions user_role[] NOT NULL DEFAULT '{}',
    sort_order       INT         NOT NULL DEFAULT 0,
    is_active        BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_menus_parent ON sys_menus(parent_id);
CREATE INDEX idx_menus_order  ON sys_menus(sort_order);

-- Seed menu asas
INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order) VALUES
  ('Dashboard',    '/admin/dashboard',    '📊', ARRAY['SUPER_ADMIN','PEGAWAI']::user_role[], 10),
  ('Pengguna',     '/admin/pengguna',     '👥', ARRAY['SUPER_ADMIN','PEGAWAI']::user_role[], 20),
  ('Pengumuman',   '/admin/pengumuman',   '📢', ARRAY['SUPER_ADMIN','PEGAWAI']::user_role[], 30),
  ('Audit',        '/admin/audit',        '📋', ARRAY['SUPER_ADMIN']::user_role[],            40),
  ('Portal Cards', '/admin/portal-cards', '🎴', ARRAY['SUPER_ADMIN']::user_role[],            50),
  ('Kod Rujukan',  '/admin/lookup',       '🗂️', ARRAY['SUPER_ADMIN']::user_role[],            60),
  ('Menu Sistem',  '/admin/menu',         '🧭', ARRAY['SUPER_ADMIN']::user_role[],            70);

-- ---------- 4. PORTAL CARDS (CMS) ----------
CREATE TABLE portal_cards (
    id           UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    title        TEXT        NOT NULL,
    description  TEXT        NOT NULL,
    icon         TEXT        NOT NULL DEFAULT '📌',
    link_url     TEXT,
    layout_order INT         NOT NULL DEFAULT 0,
    is_active    BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_portal_cards_order ON portal_cards(layout_order);

INSERT INTO portal_cards (title, description, icon, layout_order, is_active) VALUES
  ('Pendaftaran Awam',    'Pengguna luaran boleh mendaftar terus. Kata laluan sementara dijana automatik.', '📝', 10, TRUE),
  ('Keselamatan Berlapis','Session cookie HttpOnly, security headers, dan rate-limiting pada endpoint sensitif.', '🛡️', 20, TRUE),
  ('RBAC',                'Peranan berperingkat: Super Admin, Pegawai, dan Pengguna Luaran.',                '👥', 30, TRUE);