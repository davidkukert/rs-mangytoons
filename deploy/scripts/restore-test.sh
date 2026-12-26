#!/usr/bin/env bash
# Proves that a backup can be restored, without touching production:
# restores BACKUP_DIR into a throwaway PostgreSQL container and compares
# row counts of the main tables with the live database.
#
#   deploy/scripts/restore-test.sh BACKUP_DIR
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/lib.sh

src="$(cd "${1:?usage: restore-test.sh BACKUP_DIR}" && pwd)"
( cd "$src" && sha256sum --quiet -c SHA256SUMS ) || die "checksum mismatch"

name="mangytoons-restore-test-$$"
pw="$(openssl rand -hex 16)"
trap 'docker rm -f -v "$name" > /dev/null 2>&1 || true' EXIT
docker run -d --name "$name" -e POSTGRES_PASSWORD="$pw" postgres:16-alpine > /dev/null
for _ in $(seq 1 60); do docker exec "$name" pg_isready -U postgres > /dev/null 2>&1 && break; sleep 1; done
sleep 2

log "restoring into a temporary database"
docker exec -i "$name" pg_restore --no-owner --no-privileges --exit-on-error \
  -U postgres -d postgres < "$src/database.dump"

tables="users works chapters pages media reading_progress audit_logs _sqlx_migrations"
query="select string_agg(t || '=' || n, ' ' order by t) from ("
first=1
for t in $tables; do
  [ $first = 1 ] || query+=" union all "
  query+="select '$t' as t, count(*) as n from $t"; first=0
done
query+=") c"

restored="$(docker exec "$name" psql -U postgres -Atc "$query")"
log "restored: $restored"
media_files=$(find "$src/media" -type f 2>/dev/null | wc -l)
log "media objects in backup: $media_files"
if [ "${COMPARE_LIVE:-1}" = 1 ]; then
  live="$(run_pg psql "$DATABASE_URL" -Atc "$query")"
  log "live:     $live"
  [ "$restored" = "$live" ] || log "note: counts differ (expected if data changed since the backup)"
fi
log "restore test passed"
