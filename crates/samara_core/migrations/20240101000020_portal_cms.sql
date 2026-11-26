-- Portal CMS Fasa A: tetapan, pautan sosial, halaman statik + menu admin.

-- ---------- Tetapan portal (satu baris) ----------
CREATE TABLE IF NOT EXISTS portal_settings (
    id                SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    hero_title        TEXT NOT NULL DEFAULT 'Selamat Datang ke Portal SAMARA',
    hero_sub          TEXT NOT NULL DEFAULT 'Daftar akaun awam untuk menghantar tempahan aset dan aduan, kemudian pantau status melalui dashboard portal anda.',
    meta_description  TEXT NOT NULL DEFAULT 'Portal rasmi SAMARA — pendaftaran, tempahan aset dan aduan.',
    footer_text       TEXT NOT NULL DEFAULT 'Hak Cipta Terpelihara',
    contact_email     TEXT,
    contact_phone     TEXT,
    robots_extra      TEXT,
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO portal_settings (id) VALUES (1)
ON CONFLICT (id) DO NOTHING;

-- ---------- Pautan sosial ----------
CREATE TABLE IF NOT EXISTS portal_social_links (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    label       TEXT NOT NULL,
    url         TEXT NOT NULL,
    icon        TEXT NOT NULL DEFAULT '🔗',
    sort_order  INT NOT NULL DEFAULT 0,
    is_active   BOOLEAN NOT NULL DEFAULT TRUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_portal_social_active
    ON portal_social_links (is_active, sort_order);

-- ---------- Halaman CMS ----------
CREATE TABLE IF NOT EXISTS cms_pages (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug              TEXT NOT NULL,
    title             TEXT NOT NULL,
    body              TEXT NOT NULL DEFAULT '',
    meta_description  TEXT,
    is_published      BOOLEAN NOT NULL DEFAULT FALSE,
    show_in_footer    BOOLEAN NOT NULL DEFAULT FALSE,
    sort_order        INT NOT NULL DEFAULT 0,
    created_by        UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_cms_pages_slug UNIQUE (slug)
);
CREATE INDEX IF NOT EXISTS idx_cms_pages_published
    ON cms_pages (is_published, sort_order);
CREATE INDEX IF NOT EXISTS idx_cms_pages_footer
    ON cms_pages (show_in_footer, is_published, sort_order);

-- Seed halaman contoh (draf)
INSERT INTO cms_pages (slug, title, body, meta_description, is_published, show_in_footer, sort_order)
SELECT 'tentang-kami', 'Tentang Kami',
       'Portal SAMARA adalah platform bersepadu untuk perkhidmatan aset dan aduan.',
       'Maklumat tentang portal SAMARA', FALSE, TRUE, 10
WHERE NOT EXISTS (SELECT 1 FROM cms_pages WHERE slug = 'tentang-kami');

INSERT INTO cms_pages (slug, title, body, meta_description, is_published, show_in_footer, sort_order)
SELECT 'dasar-privasi', 'Dasar Privasi',
       'Maklumat peribadi anda dilindungi mengikut polisi organisasi.',
       'Dasar privasi portal SAMARA', FALSE, TRUE, 20
WHERE NOT EXISTS (SELECT 1 FROM cms_pages WHERE slug = 'dasar-privasi');

-- ---------- Menu admin: kumpulan Portal CMS ----------
INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active, parent_id)
SELECT 'Portal CMS', '/__menu__/portal-cms', '🌐', ARRAY['SUPER_ADMIN']::text[], 40, TRUE, NULL
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/__menu__/portal-cms');

UPDATE sys_menus SET
  title = 'Portal CMS', icon = '🌐',
  role_permissions = ARRAY['SUPER_ADMIN']::text[],
  sort_order = 40, is_active = TRUE, parent_id = NULL
WHERE url = '/__menu__/portal-cms';

-- Anak: Tetapan, Halaman; pindah Portal Cards + Pengumuman ke bawah kumpulan ini
DO $$
DECLARE
  pid UUID;
BEGIN
  SELECT id INTO pid FROM sys_menus WHERE url = '/__menu__/portal-cms' LIMIT 1;

  INSERT INTO sys_menus (title, url, icon, parent_id, role_permissions, sort_order, is_active)
  SELECT 'Tetapan Portal', '/admin/portal-settings', '⚙️', pid,
         ARRAY['SUPER_ADMIN']::text[], 41, TRUE
  WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/portal-settings');

  UPDATE sys_menus SET
    title = 'Tetapan Portal', icon = '⚙️', parent_id = pid,
    role_permissions = ARRAY['SUPER_ADMIN']::text[],
    sort_order = 41, is_active = TRUE
  WHERE url = '/admin/portal-settings';

  INSERT INTO sys_menus (title, url, icon, parent_id, role_permissions, sort_order, is_active)
  SELECT 'Halaman', '/admin/halaman', '📄', pid,
         ARRAY['SUPER_ADMIN']::text[], 43, TRUE
  WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/halaman');

  UPDATE sys_menus SET
    title = 'Halaman', icon = '📄', parent_id = pid,
    role_permissions = ARRAY['SUPER_ADMIN']::text[],
    sort_order = 43, is_active = TRUE
  WHERE url = '/admin/halaman';

  UPDATE sys_menus SET
    parent_id = pid, sort_order = 42, is_active = TRUE,
    role_permissions = ARRAY['SUPER_ADMIN']::text[]
  WHERE url = '/admin/portal-cards';

  UPDATE sys_menus SET
    parent_id = pid, sort_order = 44, is_active = TRUE,
    role_permissions = ARRAY['SUPER_ADMIN']::text[]
  WHERE url = '/admin/pengumuman';
END $$;
