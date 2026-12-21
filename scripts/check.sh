#!/usr/bin/env bash
# Run every formatter/linter/test used before closing a phase commit.
set -euo pipefail
cd "$(dirname "$0")/.."
echo "==> rust: fmt";    cargo fmt --all --check
echo "==> rust: clippy"; cargo clippy --workspace --all-targets -- -D warnings
echo "==> rust: test";   cargo test --workspace
for app in reader-web admin-web; do
  echo "==> $app: lint/typecheck/test"
  (cd "apps/$app" && npm run lint && npm run typecheck && npm test)
done
git diff --check
