#!/bin/sh
# The server that draws the public pages of the reader (service `pages`).
set -eu
: "${API_INTERNAL_URL:?API_INTERNAL_URL is required, e.g. http://api:8787}"
export LD_LIBRARY_PATH=/srv/pages/lib
export NUXT_API_INTERNAL_URL="${API_INTERNAL_URL%/}/graphql"
# put in by the web server, as in the files (entrypoint.sh)
export NUXT_PUBLIC_API_URL=__MANGYTOONS_API_URL__
# their styles go inside the pages
export PAGES_FILES=/usr/share/nginx/html
# dates in the page are of Brazil until the browser puts its own
export TZ="${TZ:-America/Sao_Paulo}" NODE_ENV=production HOST=0.0.0.0 PORT=3000
exec /srv/pages/lib/node --max-old-space-size="${PAGES_HEAP_MB:-192}" /srv/pages/server/index.mjs
