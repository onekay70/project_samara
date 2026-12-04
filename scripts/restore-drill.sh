#!/usr/bin/env bash
# Drill restore staging — ukur masa dan log ke backups/drill-log.csv
#   ./scripts/restore-drill.sh backups/samara-….dump
# WAJIB: DATABASE_URL = staging (bukan prod / samara_test_*).
set -euo pipefail

DUMP="${1:?guna: $0 path/ke/dump}"
DATABASE_URL="${DATABASE_URL:?DATABASE_URL wajib}"
LOG_DIR="${BACKUP_DIR:-backups}"
LOG_CSV="$LOG_DIR/drill-log.csv"

case "$DATABASE_URL" in
  *prod*|*production*) echo "REFUSE: prod"; exit 2 ;;
  *samara_test_*) echo "REFUSE: DB ujian"; exit 2 ;;
esac

mkdir -p "$LOG_DIR"
[[ -f "$LOG_CSV" ]] || echo "tarikh,dump,saiz_bait,saat,status,nota" > "$LOG_CSV"

size=$(wc -c < "$DUMP" | tr -d ' ')
start=$(date +%s)
set +e
./scripts/restore.sh "$DUMP"
rc=$?
set -e
end=$(date +%s)
secs=$((end - start))
status="OK"
nota=""
if [[ $rc -ne 0 ]]; then
  status="FAIL"
  nota="exit=$rc"
fi

stamp=$(date -Iseconds)
echo "$stamp,$(basename "$DUMP"),$size,$secs,$status,$nota" >> "$LOG_CSV"
echo "Drill: ${secs}s status=$status (log → $LOG_CSV)"
exit $rc
