#!/usr/bin/env bash
# Backs up the database (pg_dump custom format) and the media bucket.
#
#   deploy/scripts/backup.sh [DEST_DIR]        (default: deploy/backups)
#
# Reads DATABASE_URL and S3_* from deploy/api.env. Works with the
# self-hosted services (compose network) and with managed ones. Run it from
# cron/systemd timer; copy DEST_DIR off the host (object storage in another
# region, for example). Nothing secret is printed.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/lib.sh

dest="${1:-backups}"
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$dest/$stamp"
target="$(cd "$dest/$stamp" && pwd)"

log "database -> $dest/$stamp/database.dump"
run_pg pg_dump --format=custom --no-owner --no-privileges --dbname="$DATABASE_URL" \
  > "$target/database.dump"
run_pg pg_restore --list < "$target/database.dump" > /dev/null   # readable archive

log "media -> $dest/$stamp/media/"
run_rclone 'mkdir -p /b/media && rclone copy --quiet "s3:$BUCKET" /b/media && tar -C /b -c media' \
  | tar -x -C "$target"

( cd "$target" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS )
log "done: $(du -sh "$target" | cut -f1) in $dest/$stamp"

# retention: keep the newest BACKUP_KEEP (default 14) backups
keep="${BACKUP_KEEP:-14}"
ls -1d "$dest"/*/ 2>/dev/null | sort | head -n -"$keep" | while read -r old; do
  log "removing old backup $old"; rm -rf "$old"
done
