#!/usr/bin/env bash
# Run the API locally (reads .env from the repository root).
# Usage: scripts/dev-api.sh [serve|migrate|seed]
set -euo pipefail
cd "$(dirname "$0")/.."
exec cargo run -p api -- "${1:-serve}"
