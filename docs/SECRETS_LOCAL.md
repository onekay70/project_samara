# Rahsia lokal (hardened `*_FILE`) — mini-PC / staging

Langkah interim sebelum Vault/AWS/Azure KMS. Samara baca **`NAME_FILE` dahulu**, kemudian `NAME` (`services/secrets.rs`).

## Susunan

```
project_samara/
  .env                 # bukan rahsia panjang — path + config awam
  secrets/             # gitignored — ACL ketat (Windows)
    database_url
    captcha_secret
    integration_secret_key
    admin_password
    smtp_pass
```

Folder `secrets/` sudah dalam `.gitignore`. **Jangan** commit atau zip folder ini ke chat/repo.

## Setup pantas

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-local-secrets.ps1
```

Skrip akan:

1. Cipta `secrets/` jika belum ada  
2. Salin nilai dari `.env` ke fail (jika fail belum wujud)  
3. Tulis semula `.env` supaya guna `*_FILE`  
4. Ketatkan ACL Windows (hanya user semasa)

Kemudian **restart** proses Samara.

## Contoh `.env` (selepas)

```env
DATABASE_URL_FILE=secrets/database_url
CAPTCHA_SECRET_FILE=secrets/captcha_secret
INTEGRATION_SECRET_KEY_FILE=secrets/integration_secret_key
ADMIN_PASSWORD_FILE=secrets/admin_password
SMTP_PASS_FILE=secrets/smtp_pass

BIND_ADDR=127.0.0.1:3500
ALLOWED_ORIGIN=https://samara.trugate.net
SESSION_SECURE=true
TRUST_PROXY=true
ADMIN_EMEL=anda@contoh.gov.my
SMTP_HOST=smtp.example.com
SMTP_PORT=587
SMTP_USER=anda@contoh.gov.my
SMTP_FROM=SAMARA <anda@contoh.gov.my>
```

Path relatif diukur dari **cwd** semasa `cargo run` / binary (biasanya root repo).

## Putar rahsia

Tukar isi fail dalam `secrets/`, restart app. Ikut jadual putar dalam [`DEPLOY.md`](DEPLOY.md).  
**Jangan** tukar `INTEGRATION_SECRET_KEY` / `FIELD_ENCRYPTION_KEY` tanpa rancangan re-encrypt data `enc:v1:`.

## Had (jujur)

Ini **bukan** cloud KMS: tiada audit pusat, tiada HSM, bergantung disk + ACL OS. Baik untuk mini-PC / staging; untuk kematangan ≥95% masih perlu secret manager jabatan.
