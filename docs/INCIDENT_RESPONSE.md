# Respons Insiden Keselamatan / PDPA (SAMARA)

Dokumen prosedur jabatan — **bukan** nasihat undang-undang. Sahkan tempoh dan rantaian dengan Pegawai Perlindungan Data / penasihat undang-undang anda.

## Sasaran masa (lalai kejuruteraan)

| Langkah | Sasaran |
|--------|---------|
| Daftar dalam `/admin/insiden` | ≤ 4 jam selepas dikesan |
| K Remasikan (SIASATAN → DIKONTAIN) | ≤ 24 jam |
| Maklum Pesuruhjaya PDP (jika pelanggaran data peribadi) | **72 jam** selepas sedar (petunjuk UI) |
| Maklum subjek data (jika berisiko tinggi) | Ikut arahan PDP / polisi jabatan |

UI menanda `pdp_overdue` selepas 72 jam jika `pdp_dimaklum_pada` masih kosong. Ini **bukan** automasi hantar kepada PDP.

## Rantaian makluman (isi nama jabatan)

1. Super Admin on-call / SOC  
2. Pegawai Perlindungan Data (DPO)  
3. Ketua Jabual / CIO  
4. Komunikasi korporat (jika awam)  
5. Pesuruhjaya Perlindungan Data Peribadi (jika wajib)

## Langkah teknikal SAMARA

1. Daftar insiden di **Insiden Keselamatan** (`/admin/insiden`) — kategori `PDPA_BREACH` dsb.  
2. Putar rahsia terlibat (`CAPTCHA_SECRET`, `INTEGRATION_SECRET_KEY`, `FIELD_ENCRYPTION_KEY`, SMTP, OIDC) — lihat `DEPLOY.md` § Putar rahsia.  
3. Semak audit (`/admin/audit`) + metrik login gagal.  
4. Jika perlu padam jejak: dual-control purge (`/admin/dual-control`).  
5. Drill restore staging jika integriti DB diragui (`scripts/restore-drill.sh`).  
6. Tanda **PDP dimaklum** dan kemaskini status hingga `DITUTUP`; eksport/audit untuk fail.

## Jangan

- Jangan padam audit untuk “bersihkan” bukti.  
- Jangan hantar butiran subjek data melalui saluran tidak dilindungi.  
- Jangan anggap pendaftaran dalam SAMARA = pematuhan PDPA lengkap.
