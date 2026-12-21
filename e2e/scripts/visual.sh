#!/usr/bin/env bash
# Visual regression tests inside the official Playwright image (see
# e2e/README.md). Needs both frontends generated with NUXT_UI_GALLERY=1.
#   bash e2e/scripts/visual.sh                 # compare with the baselines
#   bash e2e/scripts/visual.sh --update        # accept the new screenshots
#   bash e2e/scripts/visual.sh -g "reader"     # extra Playwright arguments
# Only `docker build`/`docker cp` are used (no bind mounts).
set -euo pipefail
export MSYS_NO_PATHCONV=1
cd "$(dirname "$0")/../.."

for app in reader-web admin-web; do
  if [ ! -f "apps/$app/.output/public/_ui/index.html" ]; then
    echo "apps/$app: run 'NUXT_UI_GALLERY=1 npm run generate' first" >&2
    exit 1
  fi
done

update=()
if [ "${1:-}" = "--update" ]; then update=(--update-snapshots=all); shift; fi

ctx="$(mktemp -d)"
name="mangytoons-visual-$$"
cleanup() { rm -rf "$ctx"; docker rm -f "$name" > /dev/null 2>&1 || true; }
trap cleanup EXIT

tar --exclude=node_modules --exclude=visual/results --exclude=test-results --exclude=playwright-report -cf - e2e | tar -xf - -C "$ctx"
mkdir -p "$ctx/sites"
cp -r apps/reader-web/.output/public "$ctx/sites/reader"
cp -r apps/admin-web/.output/public "$ctx/sites/admin"
cp e2e/visual/Dockerfile "$ctx/Dockerfile"
native_ctx="$(cygpath -w "$ctx" 2> /dev/null || echo "$ctx")"
docker build -q -t mangytoons-visual "$native_ctx" > /dev/null

status=0
docker create --name "$name" -e CI="${CI:-}" mangytoons-visual "${update[@]}" "$@" > /dev/null
docker start -a "$name" || status=$?

rm -rf e2e/visual/results
docker cp "$name:/work/e2e/visual/results" e2e/visual/results > /dev/null 2>&1 || true
if [ ${#update[@]} -gt 0 ]; then
  rm -rf e2e/visual/__screenshots__
  docker cp "$name:/work/e2e/visual/__screenshots__" e2e/visual/__screenshots__ > /dev/null
fi
exit "$status"
