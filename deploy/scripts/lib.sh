# Shared helpers for backup/restore (sourced, not executed).
env_file="${RESTORE_ENV_FILE:-${API_ENV_FILE:-api.env}}"
[ -f "$env_file" ] || { echo "missing $env_file (copy env/api.<env>.env.example)" >&2; exit 1; }
set -a; . "./$env_file"; set +a

# Containers join the stack network when it exists, so the self-hosted
# services are reachable as postgres:5432 / storage:9000.
project="mangytoons-${ENVIRONMENT:-production}"
[ -f .env ] && project="mangytoons-$(sed -n 's/^ENVIRONMENT=//p' .env | tail -1)"
network="${project}_default"
net_args=()
docker network inspect "$network" > /dev/null 2>&1 && net_args=(--network "$network")

# Git Bash on Windows: keep container paths unconverted.
export MSYS_NO_PATHCONV=1

log() { printf '[%s] %s\n' "$(date -u +%H:%M:%S)" "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
db_label() { printf '%s' "$DATABASE_URL" | sed -E 's#^[a-z]+://([^:@/]*)(:[^@]*)?@#\1@#'; }

# pg tools matching the server major version; credentials stay in the env
run_pg() {
  docker run --rm -i "${net_args[@]}" -e DATABASE_URL postgres:16-alpine "$@"
}

# rclone against any S3-compatible endpoint (remote name "s3"). Data moves
# through stdin/stdout as tar, so no bind mount is needed (works with remote
# Docker hosts too). Usage: run_rclone [-i] 'shell script using rclone'
run_rclone() {
  local interactive=()
  [ "$1" = "-i" ] && { interactive=(-i); shift; }
  docker run --rm "${interactive[@]}" "${net_args[@]}" \
    -e RCLONE_CONFIG_S3_TYPE=s3 -e RCLONE_CONFIG_S3_PROVIDER=Other \
    -e RCLONE_CONFIG_S3_ENDPOINT="$S3_ENDPOINT" -e RCLONE_CONFIG_S3_REGION="${S3_REGION:-us-east-1}" \
    -e RCLONE_CONFIG_S3_ACCESS_KEY_ID="$S3_ACCESS_KEY" -e RCLONE_CONFIG_S3_SECRET_ACCESS_KEY="$S3_SECRET_KEY" \
    -e RCLONE_CONFIG_S3_FORCE_PATH_STYLE=true -e RCLONE_LOG_LEVEL=ERROR -e BUCKET="$S3_BUCKET" \
    --entrypoint sh rclone/rclone:1.70 -c "$1"
}
