-- Fasa H: letterhead rasmi organisasi untuk surat rekod modul.

CREATE TABLE IF NOT EXISTS org_letterhead (
    id              SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    org_name        TEXT NOT NULL DEFAULT '',
    jabatan         TEXT NOT NULL DEFAULT '',
    alamat          TEXT NOT NULL DEFAULT '',
    rujukan_prefix  TEXT NOT NULL DEFAULT 'SAMARA',
    sign_label      TEXT NOT NULL DEFAULT 'Disahkan oleh',
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO org_letterhead (id) VALUES (1)
ON CONFLICT (id) DO NOTHING;

INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
SELECT 'Letterhead Surat', '/admin/letterhead', '🏛️', ARRAY['SUPER_ADMIN']::text[], 77, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/letterhead');
