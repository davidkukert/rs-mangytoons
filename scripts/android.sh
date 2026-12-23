#!/usr/bin/env bash
# Build the Android app (docs/frontend/android.md).
# Usage: scripts/android.sh [debug|release]
# debug: the API of this computer, unless API_URL, MEDIA_ORIGIN and SITE_URL say otherwise.
set -euo pipefail
cd "$(dirname "$0")/../apps/reader-android"
kind="${1:-debug}"
case "$kind" in debug|release) ;; *) echo "usage: scripts/android.sh [debug|release]" >&2; exit 1 ;; esac
[ -n "${ANDROID_HOME:-}" ] || { echo "ANDROID_HOME is not set (see docs/frontend/android.md)" >&2; exit 1; }
[ -n "${JAVA_HOME:-}" ] || command -v java > /dev/null || { echo "Java 21 not found (see docs/frontend/android.md)" >&2; exit 1; }
# apksigner looks for java only in the PATH
[ -z "${JAVA_HOME:-}" ] || PATH="$JAVA_HOME/bin:$PATH"
[ -x ../reader-web/node_modules/.bin/nuxt ] || (cd ../reader-web && npm ci)
[ -x node_modules/.bin/cap ] || npm ci
if [ "$kind" = release ]; then node build-web.mjs --release; else node build-web.mjs; fi
npx cap sync android
cd android
if [ "$kind" = release ]; then ./gradlew assembleRelease bundleRelease; else ./gradlew assembleDebug; fi
for file in $(find "$PWD/app/build/outputs" \( -path "*/apk/$kind/*" -name '*.apk' \) -o -name "*-$kind.aab" | sort); do
  unzip -l "$file" | grep 'assets/public/_nuxt/' > /dev/null || { echo "$file has no code of the reader" >&2; exit 1; }
  echo "$file"
done
if [ "$kind" = release ] && [ -n "${ANDROID_KEYSTORE:-}" ]; then
  # what the site needs to offer the app (docs/frontend/android.md)
  signer="$(ls -d "$ANDROID_HOME"/build-tools/*/apksigner | sort -V | tail -1)"
  version="$(sed -nE 's/^version = "(.+)"$/\1/p' ../../../Cargo.toml | head -1)"
  out="$PWD/../release"
  apk="mangytoons-$version.apk"
  rm -rf "$out" && mkdir -p "$out"
  cp app/build/outputs/apk/release/app-release.apk "$out/$apk"
  # upper case and in pairs, as Android wants it in assetlinks.json
  certificate="$("$signer" verify --print-certs "$out/$apk" | sed -nE 's/.*certificate SHA-256 digest: ([0-9a-f]{64})$/\1/p' | head -1 | tr a-f A-F | sed -E 's/(..)/\1:/g; s/:$//')"
  [ -n "$certificate" ] || { echo "the app is not signed" >&2; exit 1; }
  printf '{ "version": "%s", "file": "%s", "size": %s, "sha256": "%s", "certificate": "%s" }\n' \
    "$version" "$apk" "$(stat -c %s "$out/$apk")" "$(sha256sum "$out/$apk" | cut -d' ' -f1)" "$certificate" > "$out/release.json"
  echo "to offer it in the site: $(realpath "$out")"
fi
