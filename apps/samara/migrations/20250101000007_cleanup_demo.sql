-- Buang modul demo (Dewan / Pesakit) dari runtime + skema.

DELETE FROM sys_menus
 WHERE url IN ('/dewan', '/pesakit')
    OR title ILIKE 'Dewan%'
    OR title ILIKE 'Pesakit%';

DELETE FROM app_modules WHERE kod IN ('dewan', 'pesakit');

DROP TABLE IF EXISTS dewan_rekod;
DROP TABLE IF EXISTS pesakit_rekod;
