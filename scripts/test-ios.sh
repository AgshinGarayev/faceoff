#!/bin/sh
# Builds the app and runs its tests on the newest iPhone simulator installed.
# Run scripts/build-ios-core.sh first.
set -eu
cd "$(dirname "$0")/.."

if [ -z "${DEVELOPER_DIR:-}" ] && ! xcodebuild -version >/dev/null 2>&1; then
    export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
fi

device=$(xcrun simctl list devices available | grep -E '^ +iPhone [0-9]' | tail -1 |
    grep -oE '[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}')
xcodebuild test -project ios/FaceOff.xcodeproj -scheme FaceOff \
    -destination "platform=iOS Simulator,id=$device" -derivedDataPath target/xcode
