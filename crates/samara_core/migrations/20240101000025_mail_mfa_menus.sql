-- Menu Super Admin: Tetapan Emel + MFA TOTP.

INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
SELECT 'Tetapan Emel', '/admin/emel', '✉️', ARRAY['SUPER_ADMIN']::text[], 78, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/emel');

INSERT INTO sys_menus (title, url, icon, role_permissions, sort_order, is_active)
SELECT 'MFA TOTP', '/admin/mfa', '🔐', ARRAY['SUPER_ADMIN']::text[], 79, TRUE
WHERE NOT EXISTS (SELECT 1 FROM sys_menus WHERE url = '/admin/mfa');
