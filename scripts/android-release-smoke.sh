#!/usr/bin/env bash
# Builds the Android release (minified by R8), installs it on the device or emulator seen by adb
# and checks that it starts without crashing. The debug build is not minified, so it never shows
# what R8 breaks (a class removed or renamed that a library creates by reflection).
#
#   scripts/android-release-smoke.sh            # build, install, launch
#   scripts/android-release-smoke.sh --no-build # the APK already built
#
# The package is com.breezone.app.smoke, signed with the debug key: it installs next to the store
# version and is uninstalled at the end.
set -euo pipefail
cd "$(dirname "$0")/../mobile"

package=com.breezone.app.smoke
apk=androidApp/build/outputs/apk/release/androidApp-release.apk

if [[ "${1:-}" != "--no-build" ]]; then
  ./gradlew :androidApp:assembleRelease -Pbreezone.smokeTest=true
fi

adb wait-for-device
adb uninstall "$package" >/dev/null 2>&1 || true
adb install "$apk"
adb logcat -c
adb logcat -b crash -c

adb shell am start -W -n "$package/com.breezone.app.MainActivity"
# The first screen, its view models and the start-up of WorkManager have time to run.
sleep 10

crash=$(adb logcat -b crash -d | grep -A 40 "Process: $package" || true)
running=$(adb shell pidof "$package" || true)
adb uninstall "$package" >/dev/null 2>&1 || true

if [[ -n "$crash" || -z "$running" ]]; then
  echo "::error::The release build of the app crashed at launch."
  echo "$crash"
  exit 1
fi
echo "The release build starts without crashing."
