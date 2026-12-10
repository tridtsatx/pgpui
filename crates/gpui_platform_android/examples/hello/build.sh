#!/usr/bin/env bash
# Builds the Rust library for arm64-v8a with cargo-ndk, packages the APK with Gradle, and (with
# `install`) installs and starts it on the connected device.
#
#   build.sh [debug|release] [install]
#
# Needs: Android SDK (ANDROID_HOME), NDK (ANDROID_NDK_HOME or $ANDROID_HOME/ndk/*), cargo-ndk,
# the aarch64-linux-android Rust target, Gradle 9 and a JDK 17-21.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
profile="${1:-debug}"
action="${2:-}"

: "${ANDROID_HOME:=/opt/android-sdk}"
: "${ANDROID_NDK_HOME:=$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"
: "${JAVA_HOME:=/usr/lib/jvm/java-21-openjdk}"
export ANDROID_HOME ANDROID_NDK_HOME JAVA_HOME

cargo_args=(-p pgpui-platform-android-hello)
gradle_task=assembleDebug
apk=debug/app-debug.apk
if [[ "$profile" == release ]]; then
    cargo_args+=(--release)
    gradle_task=assembleRelease
    apk=release/app-release.apk
fi

# The repository pins a toolchain without the Android targets; use the stable one that has them.
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-line-tables-only}"

cargo ndk -t arm64-v8a -P 26 -o "$here/android/app/src/main/jniLibs" build "${cargo_args[@]}"
gradle -p "$here/android" "$gradle_task"

apk="$here/android/app/build/outputs/apk/$apk"
echo "built $apk"
if [[ "$action" == install ]]; then
    adb install -r "$apk"
    adb shell am start -n dev.hdvt.gpui.hello/.MainActivity
fi
