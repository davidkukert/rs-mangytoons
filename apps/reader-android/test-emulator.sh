#!/usr/bin/env bash
# Runs ReaderTest in the connected device or emulator. Straight through adb:
# Gradle calls it a success even when no test runs.
set -euo pipefail
cd "$(dirname "$0")/android/app/build/outputs/apk"
adb install -r -t debug/app-debug.apk
adb install -r -t androidTest/debug/app-debug-androidTest.apk
adb logcat -c
result="$(adb shell am instrument -w app.mangytoons.reader.debug.test/androidx.test.runner.AndroidJUnitRunner)"
echo "$result"
grep -qE '^OK \([1-9][0-9]* tests?\)' <<< "$result" || { adb logcat -d -t 500; exit 1; }
