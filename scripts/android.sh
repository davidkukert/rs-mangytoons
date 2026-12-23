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
