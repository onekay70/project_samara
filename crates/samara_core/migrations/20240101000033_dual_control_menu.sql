-- Menu Dual-Control + Insiden (PDPA) untuk Super Admin.
INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
SELECT 'Dual-Control', '/admin/dual-control', 'ti-shield-lock', ARRAY['SUPER_ADMIN']::text[], 80, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/dual-control');

INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
SELECT 'Insiden Keselamatan', '/admin/insiden', 'ti-alert-triangle', ARRAY['SUPER_ADMIN']::text[], 81, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/insiden');
