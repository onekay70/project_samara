#!/usr/bin/env bash
# Restore staging sahaja. JANGAN overwrite prod tanpa pengesahan bertulis.
#   ./scripts/restore.sh backups/samara-YYYYMMDD-HHMMSS.dump
set -euo pipefail

DUMP="${1:?guna: $0 path/ke/dump}"
DATABASE_URL="${DATABASE_URL:?DATABASE_URL wajib}"

case "$DATABASE_URL" in
  *prod*|*production*)
    echo "REFUSE: DATABASE_URL nampak produksi. Guna staging."
    exit 2
    ;;
  *samara_test_*)
    echo "REFUSE: DB ujian."
    exit 2
    ;;
esac

echo "Restore $DUMP → $DATABASE_URL"
pg_restore --clean --if-exists --dbname="$DATABASE_URL" "$DUMP"
echo "OK restore. Boot app + semak /health /health/ready."
