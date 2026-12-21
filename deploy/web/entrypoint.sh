#!/bin/sh
# Runs before nginx starts (nginx image /docker-entrypoint.d hook):
#  1. injects API_URL into the generated HTML (runtime config of the SPA);
#  2. computes CSP hashes of the inline scripts Nuxt emits (import map and
#     runtime config) so no 'unsafe-inline' is needed;
#  3. writes the security headers included by the static site.conf.
# Only /tmp is written, so the container can run with a read-only filesystem.
set -eu

: "${API_URL:?API_URL is required, e.g. https://api.example.com/graphql}"
case "$API_URL" in
  https://*|http://localhost*|http://127.0.0.1*) ;;
  *) echo "API_URL must use https (got: $API_URL)" >&2; exit 1 ;;
esac
case "$API_URL" in
  *[\"\'\#\ \<\>\\]*) echo "API_URL contains invalid characters" >&2; exit 1 ;;
esac
MEDIA_ORIGIN="${MEDIA_ORIGIN:-}"
case "$MEDIA_ORIGIN" in
  *[\"\'\#\ \<\>\\\;]*) echo "MEDIA_ORIGIN contains invalid characters" >&2; exit 1 ;;
esac

# The image is read-only at run time: work on a copy in /tmp (tmpfs).
html=/tmp/site
rm -rf "$html" && cp -r /usr/share/nginx/html "$html"
find "$html" -name '*.html' -exec sed -i "s#__MANGYTOONS_API_URL__#${API_URL}#g" {} +
# preconnect to the media storage (reader), or no tag when it is not set
if [ -n "$MEDIA_ORIGIN" ]; then
  find "$html" -name '*.html' -exec sed -i "s#__MANGYTOONS_MEDIA_ORIGIN__#${MEDIA_ORIGIN}#g" {} +
else
  find "$html" -name '*.html' -exec sed -i 's#<link rel="preconnect" href="__MANGYTOONS_MEDIA_ORIGIN__"[^>]*>##g' {} +
fi

# origin of the API (scheme://host[:port]) for connect-src
api_origin=$(printf '%s' "$API_URL" | sed -E 's#^(https?://[^/]+).*#\1#')

# sha256 of every distinct inline <script> body (single-line output of nuxt generate)
hashes=""
for f in "$html/200.html" "$html/index.html"; do
  [ -f "$f" ] || continue
  grep -o '<script[^>]*>[^<]*</script>' "$f" | grep -v ' src=' | grep -v 'application/json' |
    sed -E 's#^<script[^>]*>##; s#</script>$##' > /tmp/inline-scripts || true
  while IFS= read -r body; do
    [ -n "$body" ] || continue
    h=$(printf '%s' "$body" | openssl dgst -sha256 -binary | openssl base64 -A)
    case " $hashes " in *" 'sha256-$h' "*) ;; *) hashes="$hashes 'sha256-$h'" ;; esac
  done < /tmp/inline-scripts
done

csp="default-src 'self'; script-src 'self'${hashes}; style-src 'self'; img-src 'self' data: blob:${MEDIA_ORIGIN:+ $MEDIA_ORIGIN}; connect-src 'self' ${api_origin}; font-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'"

mkdir -p /tmp/nginx
cat > /tmp/nginx/security-headers.inc <<CONF
add_header Content-Security-Policy "${csp}" always;
add_header X-Content-Type-Options "nosniff" always;
add_header X-Frame-Options "DENY" always;
add_header Referrer-Policy "no-referrer" always;
add_header Permissions-Policy "camera=(), microphone=(), geolocation=(), payment=()" always;
add_header Cross-Origin-Opener-Policy "same-origin" always;
CONF
echo "mangytoons: API_URL=${API_URL} media=${MEDIA_ORIGIN:-none} inline-script-hashes=$(echo "$hashes" | wc -w)"
