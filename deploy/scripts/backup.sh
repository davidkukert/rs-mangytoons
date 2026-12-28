#!/usr/bin/env bash
# Backs up the database (pg_dump custom format) and the media bucket.
#
#   deploy/scripts/backup.sh [DEST_DIR]        (default: deploy/backups)
#
# Every backup is a complete folder, but an image already in the previous one is
# a hard link to it: it takes no more space, and only new images are downloaded.
# Removing a backup never affects the others.
#
# Reads DATABASE_URL and S3_* from deploy/api.env. Works with the
# self-hosted services (compose network) and with managed ones. Run it from
# cron/systemd timer; copy DEST_DIR off the host (object storage in another
# region, for example). Nothing secret is printed.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/lib.sh

keep="${BACKUP_KEEP:-14}"
[[ "$keep" =~ ^[1-9][0-9]*$ ]] || die "BACKUP_KEEP must be a number from 1 up"
dest="${1:-backups}"
mkdir -p "$dest"
dest="$(cd "$dest" && pwd)"
stamp="$(date -u +%Y%m%dT%H%M%SZ)"
backups() { find "$dest" -mindepth 1 -maxdepth 1 -type d -regextype posix-extended -regex '.*/[0-9]{8}T[0-9]{6}Z' | sort; }
previous="$(backups | tail -n 1)"

# it only gets its final name when complete
target="$dest/$stamp.partial"
work="$(mktemp -d)"
trap 'rm -rf "$target" "$work"' EXIT
find "$dest" -mindepth 1 -maxdepth 1 -type d -name '*Z.partial' -mmin +1440 -exec rm -rf {} +   # of a run that was killed
mkdir "$target"

log "database -> $dest/$stamp/database.dump"
run_pg pg_dump --format=custom --no-owner --no-privileges --dbname="$DATABASE_URL" \
  > "$target/database.dump"
run_pg pg_restore --list < "$target/database.dump" > /dev/null   # readable archive

log "media -> $dest/$stamp/media/"
export LC_ALL=C   # one order for sort and comm
# "md5  path", as md5sum prints it; without an md5 the image is always downloaded
bucket_list() {
  run_rclone 'rclone lsf -R --files-only --format hp --hash MD5 --separator "  " "s3:$BUCKET"' | sort
}
bucket_list > "$work/bucket"
: > "$work/have"
if [ -n "$previous" ] && [ -d "$previous/media" ]; then
  # read again rather than trusted: a damaged file is downloaded, not carried on
  ( cd "$previous/media" && find . -type f -printf '%P\0' | xargs -0 -r md5sum ) | sort > "$work/have"
  cp -al "$previous/media" "$target/media" 2> /dev/null || {
    log "no hard links in $dest: this backup takes the space of a full copy"
    rm -rf "$target/media"; cp -a "$previous/media" "$target/media"
  }
  # gone from the bucket, or different there
  comm -13 "$work/bucket" "$work/have" | cut -c35- | tr '\n' '\0' \
    | ( cd "$target/media" && xargs -0 -r rm -f -- )
  find "$target/media" -mindepth 1 -type d -empty -delete
fi
mkdir -p "$target/media"
comm -23 "$work/bucket" "$work/have" | sed 's/^[^ ]*  //' > "$work/new"
if [ -s "$work/new" ]; then
  run_rclone -i 'cat > /new && mkdir -p /b/media \
    && rclone copy --files-from-raw /new "s3:$BUCKET" /b/media && tar -C /b -c media' \
    < "$work/new" | tar -x -C "$target"
fi

# everything listed has to be here, unless it was erased from the site meanwhile
paths() { sed 's/^[^ ]*  //' | sort; }
missing() { comm -23 <(paths < "$work/bucket") <(cd "$target/media" && find . -type f -printf '%P\n' | sort); }
if [ -n "$(missing)" ]; then
  bucket_list > "$work/again"
  lost="$(comm -12 <(missing) <(paths < "$work/again") | wc -l)"
  [ "$lost" = 0 ] || die "$lost images of the bucket did not arrive: run it again"
fi

( cd "$target" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS )
mv "$target" "$dest/$stamp"
log "done: $(wc -l < "$work/bucket") images, $(wc -l < "$work/new") of them new, in $dest/$stamp"

# retention: keep the newest BACKUP_KEEP (default 14) backups
backups | head -n -"$keep" | while read -r old; do
  log "removing old backup $old"; rm -rf "$old"
done
log "all the backups take $(du -sh "$dest" | cut -f1)"
