#!/bin/sh
# Builds ios/GameCore, the Swift package that wraps game-core, from game-core-ffi.
set -eu
cd "$(dirname "$0")/.."

# Use Xcode even when only the command line tools are selected.
if [ -z "${DEVELOPER_DIR:-}" ] && ! xcodebuild -version >/dev/null 2>&1; then
    export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
fi
export IPHONEOS_DEPLOYMENT_TARGET=17.0

device=aarch64-apple-ios
simulator=aarch64-apple-ios-sim
package=ios/GameCore
target=${CARGO_TARGET_DIR:-target}
lib=libgame_core_ffi.a
staging=$target/ios-core

rustup target add "$device" "$simulator"
for platform in "$device" "$simulator"; do
    cargo rustc --locked --release -p game-core-ffi --lib --crate-type staticlib --target "$platform"
done

# Headers go in a folder named after the module. Otherwise every static
# XCFramework in the app would copy its module.modulemap to the same place.
rm -rf "$staging"
mkdir -p "$staging/swift" "$staging/headers/GameCoreFFI"
bindgen() {
    cargo run --locked --quiet -p game-core-ffi --features bindgen --bin uniffi-bindgen-swift -- "$@"
}
bindgen --swift-sources "$target/$device/release/$lib" "$staging/swift"
bindgen --headers --modulemap --module-name GameCoreFFI --modulemap-filename module.modulemap \
    "$target/$device/release/$lib" "$staging/headers/GameCoreFFI"

rm -rf "$package/GameCoreFFI.xcframework" "$package/Sources/GameCore/Generated"
xcodebuild -create-xcframework \
    -library "$target/$device/release/$lib" -headers "$staging/headers" \
    -library "$target/$simulator/release/$lib" -headers "$staging/headers" \
    -output "$package/GameCoreFFI.xcframework"
mkdir -p "$package/Sources/GameCore"
mv "$staging/swift" "$package/Sources/GameCore/Generated"
