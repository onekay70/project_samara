-- Kebenaran domain (halus) untuk Inventori & Peminjaman.
-- SUPER_ADMIN kekal '*' ; PEGAWAI dapat lihat+urus kedua-dua modul.
UPDATE roles
SET kebenaran = (
    SELECT ARRAY(
        SELECT DISTINCT unnest(
            kebenaran || ARRAY[
                'inventori.lihat',
                'inventori.urus',
                'peminjaman.lihat',
                'peminjaman.urus'
            ]
        )
    )
)
WHERE kod = 'PEGAWAI';
