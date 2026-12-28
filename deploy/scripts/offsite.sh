#!/usr/bin/env bash
# Keeps the backups in another place: an S3-compatible bucket (Cloudflare R2,
# for example), private and used only for this.
#
#   deploy/scripts/offsite.sh push [BACKUPS_DIR]      newest database.dump + media
#   deploy/scripts/offsite.sh fetch DEST_DIR [STAMP]  brings one back, ready for
#                                                     restore-test.sh / restore.sh
#
# In the bucket: db/STAMP/ (kept OFFSITE_KEEP days, default 30), media/ (only
# what changed is sent) and removed/STAMP/ (images erased from the site, kept as long).
# Reads R2_ENDPOINT, R2_BUCKET, R2_ACCESS_KEY and R2_SECRET_KEY from OFFSITE_ENV
# (default deploy/offsite.env). Nothing secret is printed.
set -euo pipefail
usage="usage: offsite.sh push [BACKUPS_DIR] | fetch DEST_DIR [STAMP]"
action="${1:?$usage}"
from="$PWD"
cd "$(dirname "$0")/.."
. scripts/lib.sh
conf="${OFFSITE_ENV:-offsite.env}"
[ -f "$conf" ] || die "missing $conf"
set -a; . "$(realpath "$conf")"; set +a
for v in R2_ENDPOINT R2_BUCKET R2_ACCESS_KEY R2_SECRET_KEY; do [ -n "${!v:-}" ] || die "$v is empty in $conf"; done

# remotes: "s3" is the site, "off" the other place
export RCLONE_CONFIG_S3_TYPE=s3 RCLONE_CONFIG_S3_PROVIDER=Other RCLONE_CONFIG_S3_ENDPOINT="$S3_ENDPOINT" \
  RCLONE_CONFIG_S3_REGION="${S3_REGION:-us-east-1}" RCLONE_CONFIG_S3_ACCESS_KEY_ID="$S3_ACCESS_KEY" \
  RCLONE_CONFIG_S3_SECRET_ACCESS_KEY="$S3_SECRET_KEY" RCLONE_CONFIG_S3_FORCE_PATH_STYLE=true \
  RCLONE_CONFIG_OFF_TYPE=s3 RCLONE_CONFIG_OFF_PROVIDER="${R2_PROVIDER:-Cloudflare}" RCLONE_CONFIG_OFF_ENDPOINT="$R2_ENDPOINT" \
  RCLONE_CONFIG_OFF_REGION="${R2_REGION:-auto}" RCLONE_CONFIG_OFF_ACCESS_KEY_ID="$R2_ACCESS_KEY" \
  RCLONE_CONFIG_OFF_SECRET_ACCESS_KEY="$R2_SECRET_KEY" RCLONE_CONFIG_OFF_NO_CHECK_BUCKET=true \
  RCLONE_LOG_LEVEL=ERROR SITE="s3:$S3_BUCKET" OFF="off:$R2_BUCKET"
offsite() {
  local names=() v
  for v in $(compgen -e | grep -E '^(RCLONE_|SITE$|OFF$|STAMP$|LIMIT$)'); do names+=(-e "$v"); done
  docker run --rm -i "${net_args[@]}" "${names[@]}" --entrypoint sh rclone/rclone:1.70 -euc "$1"
}

case "$action" in
  push)
    dir="$(cd "$from" && cd "${2:-$OLDPWD/backups}" && pwd)" || die "no backups folder"
    export STAMP LIMIT
    STAMP="$(ls -1 "$dir" | grep -E '^[0-9]{8}T[0-9]{6}Z$' | sort | tail -1)"
    [ -n "$STAMP" ] || die "no backup in $dir: run backup.sh first"
    ( cd "$dir/$STAMP" && grep ' ./database.dump$' SHA256SUMS | sha256sum --quiet -c ) || die "the backup is damaged"
    LIMIT="$(date -u -d "-${OFFSITE_KEEP:-30} days" +%Y%m%dT%H%M%SZ)"
    log "database $STAMP -> offsite"
    offsite 'rclone rcat "$OFF/db/$STAMP/database.dump"' < "$dir/$STAMP/database.dump"
    # checked against what arrived there, not what was sent
    [ "$(offsite 'rclone cat "$OFF/db/$STAMP/database.dump"' < /dev/null | sha256sum | cut -d' ' -f1)" = \
      "$(sha256sum < "$dir/$STAMP/database.dump" | cut -d' ' -f1)" ] || die "the copy of the database is different"
    log "media -> offsite"
    offsite '
      rclone lsf "$SITE" > /dev/null
      rclone sync "$SITE" "$OFF/media" --backup-dir "$OFF/removed/$STAMP" --fast-list
      for d in db removed; do
        rclone lsf --dirs-only "$OFF/$d" 2> /dev/null | tr -d / | while read -r s; do
          [ "$s" \> "$LIMIT" ] || rclone purge "$OFF/$d/$s"
        done
      done
      rclone size "$OFF"' < /dev/null
    touch "$dir/.offsite"   # alerts.sh looks at its date
    log "done"
    ;;
  fetch)
    dest="$(cd "$from" && mkdir -p "${2:?$usage}" && cd "$2" && pwd)"
    [ -z "$(ls -A "$dest")" ] || die "$dest is not empty"
    export STAMP="${3:-$(offsite 'rclone lsf --dirs-only "$OFF/db"' < /dev/null | tr -d / | sort | tail -1)}"
    [ -n "$STAMP" ] || die "nothing there yet"
    log "bringing $STAMP"
    offsite '
      mkdir -p /b/media
      rclone copy "$OFF/db/$STAMP" /b
      rclone copy "$OFF/media" /b/media
      # images erased from the site after that backup, which its database still has
      rclone lsf --dirs-only "$OFF/removed" 2> /dev/null | tr -d / | while read -r s; do
        [ "$s" \< "$STAMP" ] || rclone copy --ignore-existing "$OFF/removed/$s" /b/media
      done
      tar -C /b -c .' < /dev/null | tar -x -C "$dest"
    [ -s "$dest/database.dump" ] || die "there is no backup $STAMP"
    ( cd "$dest" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS )
    log "ready in $dest"
    ;;
  *) die "$usage" ;;
esac
