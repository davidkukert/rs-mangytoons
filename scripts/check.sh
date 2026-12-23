#!/usr/bin/env bash
# Run every formatter/linter/test used before closing a phase commit.
set -euo pipefail
cd "$(dirname "$0")/.."
# Integration tests need DATABASE_URL (PostgreSQL from compose.yaml).
if [ -f .env ]; then set -a; . ./.env; set +a; fi
echo "==> rust: fmt";    cargo fmt --all --check
echo "==> rust: clippy"; cargo clippy --workspace --all-targets -- -D warnings
echo "==> rust: test";   cargo test --workspace
for app in reader-web admin-web; do
  echo "==> $app: lint/typecheck/test"
  (cd "apps/$app" && npm run lint && npm run typecheck && npm test)
done
if [ -d e2e/node_modules ]; then
  echo "==> e2e: typecheck"
  (cd e2e && npx tsc --noEmit -p .)
fi
if [ -f apps/reader-web/.output/public/_ui/index.html ] && [ -f apps/admin-web/.output/public/_ui/index.html ] \
  && docker info > /dev/null 2>&1; then
  echo "==> visual regression (uses the current builds in apps/*/.output)"
  bash e2e/scripts/visual.sh
else
  echo "==> visual regression: skipped (needs Docker and both apps generated with NUXT_UI_GALLERY=1)"
fi
git diff --check
# Cargo never deletes the output of older code
size="$(du -sm target 2> /dev/null | cut -f1)"
if [ "${size:-0}" -gt 15000 ]; then
  echo "target/ has $((size / 1000)) GB. To free most of it: cargo clean --workspace"
fi
