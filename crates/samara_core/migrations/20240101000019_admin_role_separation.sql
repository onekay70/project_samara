-- Asingkan pentadbiran daripada operasi pegawai.
-- PEGAWAI: tiada admin.akses / kebenaran enjin admin (domain diberi oleh migrasi app).
-- Menu /admin/*: SUPER_ADMIN sahaja.

UPDATE roles
SET kebenaran = COALESCE((
    SELECT ARRAY(
        SELECT DISTINCT u
        FROM unnest(kebenaran) AS u
        WHERE u NOT IN (
            'admin.akses',
            'audit.lihat',
            'modul.urus',
            'pengguna.urus'
        )
    )
), '{}'::text[])
WHERE kod = 'PEGAWAI';

UPDATE sys_menus
SET role_permissions = ARRAY['SUPER_ADMIN']::text[]
WHERE url IN (
    '/admin/dashboard',
    '/admin/pengguna',
    '/admin/pengumuman'
);
