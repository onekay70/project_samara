-- Portal awam: PENGGUNA_LUARAN boleh lihat + hantar tempahan aset (bukan urus).
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY[
                'peminjaman.lihat',
                'peminjaman.hantar'
            ]
        )
    )
)
WHERE kod = 'PENGGUNA_LUARAN';
