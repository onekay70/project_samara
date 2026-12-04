-- Master jabatan/unit (Fasa Q) — rujukan untuk skop; users.jabatan kekal teks.
CREATE TABLE IF NOT EXISTS org_jabatan (
    kod         TEXT PRIMARY KEY,
    nama        TEXT NOT NULL,
    aktif       BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order  INT NOT NULL DEFAULT 100,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO org_jabatan (kod, nama, sort_order) VALUES
    ('UNIT_IT', 'Unit Teknologi Maklumat', 10),
    ('UNIT_A', 'Unit A', 20),
    ('UNIT_B', 'Unit B', 30),
    ('UNIT_PENTADBIRAN', 'Unit Pentadbiran', 40)
ON CONFLICT (kod) DO NOTHING;

-- Selaraskan seed Super Admin (jika masih teks lama) ke nama rasmi.
UPDATE users SET jabatan = 'Unit Teknologi Maklumat'
 WHERE NULLIF(BTRIM(jabatan), '') IS NULL
    OR BTRIM(jabatan) IN ('Unit Teknologi Maklumat', 'IT', 'ICT');
