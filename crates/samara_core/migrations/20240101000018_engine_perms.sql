-- Kebenaran enjin lebih halus (di samping admin.akses).
-- SUPER_ADMIN kekal '*'; PEGAWAI dapat kebenaran baca/urus teras.
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY[
                'audit.lihat',
                'pengguna.urus',
                'modul.urus'
            ]
        )
    )
)
WHERE kod = 'PEGAWAI';
