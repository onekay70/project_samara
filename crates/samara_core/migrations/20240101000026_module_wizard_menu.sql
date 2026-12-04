-- Menu Super Admin: Wizard Module Registry (Fasa D).

INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
SELECT 'Wizard Modul', '/admin/module-wizard', '🧙', ARRAY['SUPER_ADMIN']::text[], 77, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/module-wizard');
