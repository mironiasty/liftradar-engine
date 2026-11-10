#!/bin/sh
# Builds the Rust core (core/trailrider-ffi) for iPhones and the simulator as
# build/core/TrailRiderCore.xcframework, and its Swift bindings as build/core/TrailRiderCore.swift.
# Xcode runs it before every build (project.yml); cargo only rebuilds what changed.
set -e
cd "$(dirname "$0")/../core"
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH"
# Xcode's own settings would steer cargo's linker toward the app's SDK.
unset SDKROOT IPHONEOS_DEPLOYMENT_TARGET MACOSX_DEPLOYMENT_TARGET
out=../ios/build/core
export IPHONEOS_DEPLOYMENT_TARGET=17.0
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build -p trailrider-ffi --release --target $target
done
gen=$out/generated
rm -rf "$gen" && mkdir -p "$gen/include"
cargo run -q -p uniffi-bindgen -- generate --library target/aarch64-apple-ios/release/libtrailrider_ffi.a \
  --language swift --out-dir "$gen"
mv "$gen/TrailRiderCoreFFI.h" "$gen/include/"
# Xcode looks for module.modulemap by that name.
mv "$gen/TrailRiderCoreFFI.modulemap" "$gen/include/module.modulemap"
cp "$gen/TrailRiderCore.swift" "$out/TrailRiderCore.swift"
rm -rf "$out/TrailRiderCore.xcframework"
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libtrailrider_ffi.a -headers "$gen/include" \
  -library target/aarch64-apple-ios-sim/release/libtrailrider_ffi.a -headers "$gen/include" \
  -output "$out/TrailRiderCore.xcframework" >/dev/null
