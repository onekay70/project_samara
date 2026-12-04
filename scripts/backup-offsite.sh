#!/usr/bin/env bash
# Muat naik dump/uploads ke stor luar (rclone / aws s3 / scp).
# Dipanggil oleh backup.sh bila BACKUP_OFFSITE_REMOTE ditetapkan.
#   BACKUP_OFFSITE_REMOTE=remote:samara-backups
#   BACKUP_OFFSITE_TOOL=rclone|aws|scp   (lalai: auto)
#   BACKUP_REQUIRE_OFFSITE=true          → gagal jika upload gagal
set -euo pipefail

SRC_DIR="${1:?guna: $0 path/ke/folder-backup [stamp]}"
STAMP="${2:-}"
REQUIRE="${BACKUP_REQUIRE_OFFSITE:-false}"
REMOTE="${BACKUP_OFFSITE_REMOTE:-}"

if [[ -z "$REMOTE" ]]; then
  echo "BACKUP_OFFSITE_REMOTE kosong — skip offsite."
  exit 0
fi

sha_file() {
  local f="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$f" > "${f}.sha256"
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$f" > "${f}.sha256"
  fi
}

upload_fail() {
  echo "ERROR: offsite gagal: $*" >&2
  case "${REQUIRE,,}" in
    1|true|yes|on) exit 1 ;;
    *) exit 0 ;;
  esac
}

TOOL="${BACKUP_OFFSITE_TOOL:-auto}"
if [[ "$TOOL" == "auto" ]]; then
  if command -v rclone >/dev/null 2>&1; then TOOL=rclone
  elif command -v aws >/dev/null 2>&1; then TOOL=aws
  elif command -v scp >/dev/null 2>&1; then TOOL=scp
  else
    upload_fail "tiada rclone/aws/scp"
  fi
fi

shopt -s nullglob
files=()
if [[ -n "$STAMP" ]]; then
  files=("$SRC_DIR"/samara-"$STAMP".dump "$SRC_DIR"/samara-uploads-"$STAMP".*)
else
  # Ambil dump terbaru + checksum
  latest=$(ls -1t "$SRC_DIR"/samara-*.dump 2>/dev/null | head -n1 || true)
  [[ -n "$latest" ]] && files+=("$latest")
fi

copied=0
for f in "${files[@]}"; do
  [[ -f "$f" ]] || continue
  sha_file "$f"
  case "$TOOL" in
    rclone)
      rclone copy "$f" "$REMOTE/" || upload_fail "rclone $f"
      [[ -f "${f}.sha256" ]] && rclone copy "${f}.sha256" "$REMOTE/" || true
      ;;
    aws)
      # REMOTE = s3://bucket/prefix
      aws s3 cp "$f" "${REMOTE%/}/$(basename "$f")" || upload_fail "aws $f"
      [[ -f "${f}.sha256" ]] && aws s3 cp "${f}.sha256" "${REMOTE%/}/$(basename "$f").sha256" || true
      ;;
    scp)
      # REMOTE = user@host:/path
      scp -q "$f" "${REMOTE%/}/" || upload_fail "scp $f"
      [[ -f "${f}.sha256" ]] && scp -q "${f}.sha256" "${REMOTE%/}/" || true
      ;;
    *)
      upload_fail "tool tidak dikenali: $TOOL"
      ;;
  esac
  echo "Offsite → $REMOTE :: $(basename "$f")"
  copied=$((copied + 1))
done

[[ "$copied" -gt 0 ]] || upload_fail "tiada fail untuk muat naik"
echo "OK offsite ($copied fail, tool=$TOOL)"
