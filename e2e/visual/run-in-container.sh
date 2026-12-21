#!/bin/sh
# Entrypoint of the visual-test image: serve both static builds, then run
# Playwright with the arguments given to e2e/scripts/visual.sh.
set -e
serve -s -l 3000 /sites/reader > /tmp/reader.log 2>&1 &
serve -s -l 3001 /sites/admin > /tmp/admin.log 2>&1 &
for port in 3000 3001; do
  i=0
  until wget -q -O /dev/null "http://localhost:$port/"; do
    i=$((i + 1)); [ "$i" -gt 60 ] && { echo "server on $port did not start"; exit 1; }
    sleep 0.5
  done
done
exec npx playwright test -c playwright.visual.config.ts "$@"
