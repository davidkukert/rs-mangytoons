#!/usr/bin/env bash
# Restores a backup made by backup.sh.
#
#   deploy/scripts/restore.sh BACKUP_DIR [--yes]
#
# DANGER: replaces the database contents and re-uploads media. Stop the API
# first (docker compose stop api) so no writes happen during the restore.
# Targets DATABASE_URL / S3_* of deploy/api.env (or RESTORE_ENV_FILE).
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/lib.sh

src="${1:?usage: restore.sh BACKUP_DIR [--yes]}"
src="$(cd "$src" && pwd)"
[ -f "$src/database.dump" ] || die "$src/database.dump not found"
( cd "$src" && sha256sum --quiet -c SHA256SUMS ) || die "checksum mismatch: backup is damaged"

if [ "${2:-}" != "--yes" ]; then
  read -r -p "Replace database and media of '$(db_label)' with $src? Type 'restore': " answer
  [ "$answer" = "restore" ] || die "aborted"
fi

log "restoring database"
run_pg pg_restore --clean --if-exists --no-owner --no-privileges --single-transaction \
  --exit-on-error --dbname="$DATABASE_URL" < "$src/database.dump"

if [ -d "$src/media" ]; then
  log "restoring media"
  tar -C "$src" -c media \
    | run_rclone -i 'mkdir -p /b && tar -x -C /b && rclone copy --quiet /b/media "s3:$BUCKET"'
fi
log "restore finished; start the API and run scripts/smoke.mjs"
