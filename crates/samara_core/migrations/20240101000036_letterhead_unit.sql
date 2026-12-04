-- Letterhead override per jabatan/unit (Fasa Q baki).
-- Jika tiada baris untuk nama jabatan → guna org_letterhead id=1.
CREATE TABLE IF NOT EXISTS org_letterhead_unit (
    jabatan_nama   TEXT PRIMARY KEY,
    org_name       TEXT NOT NULL DEFAULT '',
    jabatan        TEXT NOT NULL DEFAULT '',
    alamat         TEXT NOT NULL DEFAULT '',
    rujukan_prefix TEXT NOT NULL DEFAULT 'SAMARA',
    sign_label     TEXT NOT NULL DEFAULT 'Disahkan oleh',
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
