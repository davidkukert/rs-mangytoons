#!/usr/bin/env bash
# Run the reader frontend on http://localhost:3000
set -euo pipefail
cd "$(dirname "$0")/../apps/reader-web"
# Check the binary, not the folder: an interrupted install leaves node_modules incomplete.
[ -x node_modules/.bin/nuxt ] || npm install
exec npm run dev
