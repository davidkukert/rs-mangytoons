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
git diff --check
