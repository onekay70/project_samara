#!/usr/bin/env bash
# Backup DB (pg_dump custom) + folder upload.
#   ./scripts/backup.sh
# Jadual (cron harian 02:15):
#   15 2 * * * cd /opt/samara && set -a && . ./.env && set +a && ./scripts/backup.sh >> backups/backup.log 2>&1
set -euo pipefail

DATABASE_URL="${DATABASE_URL:?DATABASE_URL wajib}"
UPLOAD_DIR="${UPLOAD_DIR:-data/uploads}"
OUT_DIR="${BACKUP_DIR:-backups}"
KEEP="${BACKUP_KEEP:-14}"

case "$DATABASE_URL" in
  *samara_test_*) echo "REFUSE: jangan dump DB ujian"; exit 2 ;;
esac

mkdir -p "$OUT_DIR"
stamp="$(date +%Y%m%d-%H%M%S)"
dump="$OUT_DIR/samara-$stamp.dump"

echo "Dump → $dump"
pg_dump --dbname="$DATABASE_URL" --format=custom --file="$dump"

if [[ -d "$UPLOAD_DIR" ]]; then
  up_tar="$OUT_DIR/samara-uploads-$stamp.tar.gz"
  echo "Upload → $up_tar"
  tar -czf "$up_tar" -C "$UPLOAD_DIR" .
else
  echo "UPLOAD_DIR tiada ($UPLOAD_DIR) — skip."
fi

# Checksum dump
if command -v sha256sum >/dev/null 2>&1; then
  sha256sum "$dump" > "${dump}.sha256"
elif command -v shasum >/dev/null 2>&1; then
  shasum -a 256 "$dump" > "${dump}.sha256"
fi

# Off-box (NAS / S3 / scp) — lihat scripts/backup-offsite.sh
if [[ -n "${BACKUP_OFFSITE_REMOTE:-}" ]]; then
  script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  bash "$script_dir/backup-offsite.sh" "$OUT_DIR" "$stamp"
fi

# Putar
ls -1t "$OUT_DIR"/samara-*.dump 2>/dev/null | tail -n +"$((KEEP + 1))" | xargs -r rm -f
ls -1t "$OUT_DIR"/samara-*.dump.sha256 2>/dev/null | tail -n +"$((KEEP + 1))" | xargs -r rm -f
ls -1t "$OUT_DIR"/samara-uploads-*.tar.gz 2>/dev/null | tail -n +"$((KEEP + 1))" | xargs -r rm -f

echo "OK backup $stamp (keep=$KEEP)"
