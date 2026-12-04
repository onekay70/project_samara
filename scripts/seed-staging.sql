-- Seed staging jabatan (Fasa Q) — jalankan pada DB staging SAHAJA.
--   psql "$DATABASE_URL" -f scripts/seed-staging.sql
-- Kata laluan contoh (Argon2 hash diganti boot seed / cipta melalui UI):
--   Gunakan /admin/pengguna selepas login Super untuk set kata laluan kukuh.
-- Skrip ini hanya pastikan master jabatan + contoh rekod domain jika jadual wujud.

BEGIN;

INSERT INTO org_jabatan (kod, nama, sort_order) VALUES
  ('UNIT_IT', 'Unit Teknologi Maklumat', 10),
  ('UNIT_A', 'Unit A', 20),
  ('UNIT_B', 'Unit B', 30),
  ('UNIT_PENTADBIRAN', 'Unit Pentadbiran', 40)
ON CONFLICT (kod) DO UPDATE SET nama = EXCLUDED.nama, aktif = TRUE;

-- Contoh aset per unit (jika modul inventori wujud) — pencipta = Super pertama.
DO $$
DECLARE
  admin_id UUID;
BEGIN
  SELECT id INTO admin_id FROM users
   WHERE id IN (SELECT user_id FROM user_roles WHERE role_kod = 'SUPER_ADMIN')
   ORDER BY created_at LIMIT 1;
  IF admin_id IS NULL THEN
    RAISE NOTICE 'Tiada Super Admin — skip inventori seed';
    RETURN;
  END IF;

  IF to_regclass('public.inventori_aset') IS NOT NULL THEN
    INSERT INTO inventori_aset (kod, nama, kategori, lokasi, status, kuantiti, catatan, created_by)
    SELECT 'STG-A-01', 'Laptop Unit A', 'IT', 'Unit A', 'AKTIF', 1, 'seed staging', admin_id
    WHERE NOT EXISTS (SELECT 1 FROM inventori_aset WHERE kod = 'STG-A-01');
    -- Tandai pencipta sebagai Unit A untuk skop (kemaskini profil melalui UI lebih baik)
  END IF;
END $$;

COMMIT;

-- Nota manual UAT:
-- 1. Cipta pegawaiA@staging / pegawaiB@staging (PEGAWAI) dengan jabatan Unit A / Unit B.
-- 2. Login setiap pegawai → cipta aduan/aset → sahkan Unit A tidak nampak rekod Unit B.
-- 3. Super nampak semua. Lihat docs/STAGING.md + UAT_GOV senario 9.
