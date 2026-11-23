-- =====================================================================
--  SUB-MENU: Kod Rujukan → Negeri / Daerah / Bandar / Poskod
-- =====================================================================

-- Pastikan parent (Kod Rujukan) ada
UPDATE sys_menus
SET icon = '🗂️', sort_order = 60
WHERE url = '/admin/lookup';

-- Tambah 4 anak (idempotent — ON CONFLICT via NOT EXISTS)
WITH parent AS (
    SELECT id FROM sys_menus WHERE url = '/admin/lookup' LIMIT 1
)
INSERT INTO sys_menus (title, url, icon, parent_id, role_permissions, sort_order)
SELECT t.title, t.url, t.icon, p.id,
       ARRAY['SUPER_ADMIN']::user_role[], t.sort_order
FROM parent p,
     (VALUES
         ('Negeri', '/admin/lookup/negeri', '📍', 61),
         ('Daerah', '/admin/lookup/daerah', '🗺️', 62),
         ('Bandar', '/admin/lookup/bandar', '🏙️', 63),
         ('Poskod', '/admin/lookup/poskod', '📮', 64)
     ) AS t(title, url, icon, sort_order)
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = t.url);