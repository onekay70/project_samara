-- =====================================================================
--  Daftar modul aplikasi: enable/disable tanpa ubah kod route (gate runtime).
--  Spesifikasi modul didaftarkan dari kod semasa boot; status kekal dalam DB.
-- =====================================================================

CREATE TABLE app_modules (
    kod              TEXT        PRIMARY KEY,
    nama             TEXT        NOT NULL,
    keterangan       TEXT        NOT NULL DEFAULT '',
    is_enabled       BOOLEAN     NOT NULL DEFAULT TRUE,
    sort_order       INT         NOT NULL DEFAULT 0,
    menu_title       TEXT,
    menu_url         TEXT,
    menu_icon        TEXT,
    role_permissions TEXT[]      NOT NULL DEFAULT '{}',
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_app_modules_enabled ON app_modules(is_enabled);

-- Menu admin untuk pengurusan modul
INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order)
SELECT 'Modul', '/admin/modules', '🧩', ARRAY['SUPER_ADMIN']::text[], 75
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/modules');
