#!/usr/bin/env bash
# Run the reader frontend on http://localhost:3000
set -euo pipefail
cd "$(dirname "$0")/../apps/reader-web"
[ -d node_modules ] || npm install
exec npm run dev
