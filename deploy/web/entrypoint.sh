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
# Google AdSense (reader only, optional): opens the policy for it on a few pages
ADSENSE_CLIENT="${ADSENSE_CLIENT:-}"
if [ -n "$ADSENSE_CLIENT" ] && ! printf '%s' "$ADSENSE_CLIENT" | grep -Eq '^ca-pub-[0-9]{16}$'; then
  echo "ADSENSE_CLIENT must be ca-pub- and 16 digits" >&2; exit 1
fi
# Behind the proxy of Cloudflare (reader only, optional): lets in what it adds
# to the pages, the check against robots and the count of visits
CLOUDFLARE_SCRIPTS="${CLOUDFLARE_SCRIPTS:-}"
case "$CLOUDFLARE_SCRIPTS" in
  ""|on) ;;
  *) echo "CLOUDFLARE_SCRIPTS must be on or empty" >&2; exit 1 ;;
esac
# Banners of Adsterra (reader only, optional): the page that shows them, in an
# address of its own (port 8081), where their code comes from and who may show it
ADS_ORIGIN="${ADS_ORIGIN:-}" ADSTERRA_ORIGIN="${ADSTERRA_ORIGIN:-}" SITE_ORIGIN="${SITE_ORIGIN:-}"
if [ -n "$ADS_ORIGIN" ]; then
  for o in "$ADS_ORIGIN" "$ADSTERRA_ORIGIN" "$SITE_ORIGIN"; do
    printf '%s' "$o" | grep -Eq '^https?://[A-Za-z0-9.-]+(:[0-9]+)?$' || { echo "ADS_ORIGIN, ADSTERRA_ORIGIN and SITE_ORIGIN must be addresses like https://ads.example.com" >&2; exit 1; }
  done
  # there, the code of the banners would reach the session of who reads
  [ "$ADS_ORIGIN" != "$SITE_ORIGIN" ] || { echo "ADS_ORIGIN can't be the address of the reader" >&2; exit 1; }
fi
# Address of the API inside the network (reader only, optional): it gives the
# tags of each page, for search engines and previews of links
API_INTERNAL_URL="${API_INTERNAL_URL:-}"
case "$API_INTERNAL_URL" in
  *[!A-Za-z0-9.:/_-]*) echo "API_INTERNAL_URL contains invalid characters" >&2; exit 1 ;;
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

# The Android app to download here (reader only, optional): the files that
# `scripts/android.sh release` leaves, in /srv/app. Without them, not offered.
app_version=""
if [ -f /srv/app/release.json ]; then
  field() { sed -nE "s/.*\"$1\": *\"([^\"]*)\".*/\1/p" /srv/app/release.json; }
  app_version=$(field version)
  printf '%s' "$app_version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$' || { echo "/srv/app/release.json has no valid version" >&2; exit 1; }
  [ -f "/srv/app/$(field file)" ] || { echo "/srv/app has no file $(field file)" >&2; exit 1; }
  cert=$(field certificate)
  printf '%s' "$cert" | grep -Eq '^([0-9A-F]{2}:){31}[0-9A-F]{2}$' || { echo "/srv/app/release.json has no valid certificate" >&2; exit 1; }
  # tells Android that this app may open the links of this site
  mkdir -p "$html/.well-known"
  printf '[{"relation":["delegate_permission/common.handle_all_urls"],"target":{"namespace":"android_app","package_name":"app.mangytoons.reader","sha256_cert_fingerprints":["%s"]}}]\n' "$cert" > "$html/.well-known/assetlinks.json"
fi
find "$html" -name '*.html' -exec sed -i "s#__MANGYTOONS_APP_VERSION__#${app_version}#g; s#__MANGYTOONS_ADS_ORIGIN__#${ADS_ORIGIN}#g" {} +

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

# Cloudflare finds the nonce in this header and puts it in its own scripts
cloudflare="" referrer="no-referrer"
if [ -n "$CLOUDFLARE_SCRIPTS" ]; then
  cloudflare=" 'nonce-\$request_id' https://static.cloudflareinsights.com"
  # the count of visits is sent to this same site, and refused without it
  referrer="same-origin"
  find "$html" -name '*.html' -exec sed -i 's#<meta name="referrer" content="no-referrer">#<meta name="referrer" content="same-origin">#' {} +
fi
# the page to pay a donation opens inside the site, and ends in one of the API
frames="https://checkout.livepix.gg ${api_origin}${ADS_ORIGIN:+ $ADS_ORIGIN}"
csp="default-src 'self'; script-src 'self'${hashes}; style-src 'self'; img-src 'self' data: blob:${MEDIA_ORIGIN:+ $MEDIA_ORIGIN}; connect-src 'self' ${api_origin}; font-src 'self'; frame-src ${frames}; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'"

# links of e-mails and invites have a secret in the address: nothing from
# outside runs where they open
secret=""
if [ -n "$cloudflare" ]; then
  secret="\"~^/(redefinir-senha|convite|emails|direitos-autorais)\" \"${csp}\";"
  csp=$(printf '%s' "$csp" | sed "s#; style-src#${cloudflare}; style-src#")
fi

mkdir -p /tmp/nginx
: > /tmp/nginx/html.inc
if [ -n "$ADSENSE_CLIENT" ]; then
  # Google only supports a nonce, new on every visit, and no list of addresses.
  # Only where ads of the network go (isNetworkPage in the reader): signing in,
  # the account, buying and reading keep the closed policy.
  find "$html" -name '*.html' -exec sed -i -E 's#<script#<script nonce="__MANGYTOONS_NONCE__"#g; s#<link rel="modulepreload"#<link nonce="__MANGYTOONS_NONCE__" rel="modulepreload"#g' {} +
  open="default-src 'self'; script-src 'nonce-\$request_id' 'strict-dynamic' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:${MEDIA_ORIGIN:+ $MEDIA_ORIGIN}; connect-src 'self' ${api_origin} https:; frame-src https:; font-src 'self' https:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'"
  pages='"~^/(catalogo|obras/[^/?]+)?/?(\?|$)"'
  cat > /tmp/nginx/policy.inc <<CONF
map \$request_uri \$mt_csp { default "${csp}"; ${secret} ${pages} "${open}"; }
map \$request_uri \$mt_nonce { default ""; ${pages} \$request_id; }
CONF
  # a page kept by the browser would have the nonce of another visit
  cat > /tmp/nginx/html.inc <<CONF
sub_filter "__MANGYTOONS_NONCE__" \$mt_nonce;
sub_filter_once off;
etag off;
if_modified_since off;
CONF
  echo "google.com, ${ADSENSE_CLIENT#ca-}, DIRECT, f08c47fec0942fa0" > "$html/ads.txt"
else
  # an empty nonce tells the reader not to offer the network
  find "$html" -name '*.html' -exec sed -i 's#<script#<script nonce=""#g' {} +
  echo "map \$request_uri \$mt_csp { default \"${csp}\"; ${secret} }" > /tmp/nginx/policy.inc
fi
if [ -n "$CLOUDFLARE_SCRIPTS" ] && [ -z "$ADSENSE_CLIENT" ]; then
  # as above: the nonce is of one visit only
  printf 'etag off;\nif_modified_since off;\n' >> /tmp/nginx/html.inc
fi

: > /tmp/nginx/share.inc
if [ -n "$API_INTERNAL_URL" ]; then
  # the tags take the place of the title and the description; without an
  # answer from the API, those two stay
  tags=$(grep -oE '<title>[^<]*</title>|<meta name="description"[^>]*>' "$html/200.html" | tr -d '\n')
  printf '%s' "$tags" > /tmp/nginx/head.html
  find "$html" -name '*.html' -exec sed -i -E 's#<meta name="description"[^>]*>##; s#<title>[^<]*</title>#<!--\# include virtual="/__head" -->#' {} +
  echo "ssi on; ssi_silent_errors on;" >> /tmp/nginx/html.inc
  dns=$(awk '/^nameserver/ { print ($2 ~ /:/) ? "[" $2 "]" : $2; exit }' /etc/resolv.conf)
  mkdir -p /tmp/nginx/cache
  cat >> /tmp/nginx/policy.inc <<CONF
proxy_cache_path /tmp/nginx/cache keys_zone=share:1m max_size=20m inactive=1h use_temp_path=off;
map \$request_uri \$mt_path { default "/"; "~^(?<mt_only>[^?&\#]*)" \$mt_only; }
CONF
  cat > /tmp/nginx/share.inc <<CONF
resolver ${dns:-127.0.0.11} valid=30s;
set \$mt_api ${API_INTERNAL_URL%/};
proxy_connect_timeout 1s;
proxy_read_timeout 2s;
proxy_cache share;
proxy_cache_use_stale error timeout updating http_500 http_502 http_503 http_504;
proxy_cache_background_update on;
proxy_cache_lock on;
proxy_pass_request_headers off;
location = /__head {
    internal;
    proxy_cache_key \$mt_path;
    proxy_pass \$mt_api/share/head?path=\$mt_path;
    proxy_intercept_errors on;
    error_page 400 404 408 429 500 502 503 504 =200 /__head_plain;
}
location = /__head_plain { internal; default_type text/html; alias /tmp/nginx/head.html; }
location = /sitemap.xml { proxy_cache_key sitemap; proxy_read_timeout 20s; proxy_pass \$mt_api/share/sitemap.xml; }
location = /robots.txt { proxy_cache_key robots; proxy_pass \$mt_api/share/robots.txt; }
location ~ "^/share/covers/(?<mt_cover>[0-9a-f-]{36})\$" {
    proxy_cache_key \$mt_cover;
    proxy_read_timeout 10s;
    proxy_pass \$mt_api/share/covers/\$mt_cover;
}
CONF
fi
# The page of the banners, open to what they load: nothing else is there.
: > /tmp/nginx/ads.inc
if [ -n "$ADS_ORIGIN" ]; then
  mkdir -p /tmp/ads
  sed "s#__ADSTERRA_ORIGIN__#${ADSTERRA_ORIGIN}#" /usr/share/mangytoons/ads.html > /tmp/ads/index.html
  cat > /tmp/nginx/ads.inc <<CONF
server {
    listen 8081;
    server_name _;
    root /tmp/ads;
    server_tokens off;
    location = / {
        add_header Content-Security-Policy "default-src https: data: blob:; script-src 'unsafe-inline' 'unsafe-eval' https: blob:; style-src 'unsafe-inline' https:; object-src 'none'; base-uri 'none'; frame-ancestors ${SITE_ORIGIN} https://localhost" always;
        add_header X-Content-Type-Options "nosniff" always;
        add_header X-Robots-Tag "noindex" always;
        add_header Permissions-Policy "camera=(), microphone=(), geolocation=(), payment=()" always;
        add_header Cache-Control "no-cache" always;
        try_files /index.html =404;
    }
    location / { return 404; }
}
CONF
fi
cat > /tmp/nginx/security-headers.inc <<CONF
add_header Content-Security-Policy \$mt_csp always;
add_header X-Content-Type-Options "nosniff" always;
add_header X-Frame-Options "DENY" always;
add_header Referrer-Policy "${referrer}" always;
add_header Permissions-Policy "camera=(), microphone=(), geolocation=(), payment=()" always;
add_header Cross-Origin-Opener-Policy "same-origin" always;
CONF
echo "mangytoons: API_URL=${API_URL} media=${MEDIA_ORIGIN:-none} adsense=${ADSENSE_CLIENT:-off} ads=${ADS_ORIGIN:-off} cloudflare=${CLOUDFLARE_SCRIPTS:-off} share=${API_INTERNAL_URL:-off} app=${app_version:-off} inline-script-hashes=$(echo "$hashes" | wc -w)"
