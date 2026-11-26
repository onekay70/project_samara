-- Buang kebenaran orphan modul demo (Dewan) daripada PEGAWAI.
UPDATE roles
SET kebenaran = COALESCE((
    SELECT ARRAY(
        SELECT DISTINCT u
        FROM unnest(kebenaran) AS u
        WHERE u NOT IN ('dewan.lihat', 'dewan.urus')
    )
), '{}'::text[])
WHERE kod = 'PEGAWAI';

-- Bersihkan sisa menu/modul demo jika masih wujud (hello / dewan / pesakit).
DELETE FROM sys_menus
 WHERE url IN ('/dewan', '/pesakit', '/demo/hello')
    OR title ILIKE 'Dewan%'
    OR title ILIKE 'Pesakit%'
    OR title ILIKE 'Hello%';

DELETE FROM app_modules WHERE kod IN ('dewan', 'pesakit', 'hello');
