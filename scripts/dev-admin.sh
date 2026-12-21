#!/usr/bin/env bash
# Run the admin frontend on http://localhost:3001
set -euo pipefail
cd "$(dirname "$0")/../apps/admin-web"
[ -d node_modules ] || npm install
exec npm run dev
