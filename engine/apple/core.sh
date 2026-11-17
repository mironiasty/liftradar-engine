#!/bin/sh
# Builds the Rust core (core/trailrider-ffi) for iPhones and the simulator, as static libraries in
# core/target/<target>/release that the apps link, and its Swift bindings: engine/apple/build/core/
# TrailRiderCore.swift and the C side they call, build/core/include. Xcode runs it before every build of an
# app that uses the engine, as the Core target (engine.yml); cargo only rebuilds what changed.
set -e
cd "$(dirname "$0")/../../core"
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH"
# Xcode's own settings would steer cargo's linker toward the app's SDK.
unset SDKROOT IPHONEOS_DEPLOYMENT_TARGET MACOSX_DEPLOYMENT_TARGET
out=../engine/apple/build/core
export IPHONEOS_DEPLOYMENT_TARGET=17.0
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build -p trailrider-ffi --release --target $target
done
# The bindings are made in a scratch folder and copied over only where they changed: Xcode precompiles
# the header as a module, and a header rewritten unchanged would still be "modified since" it.
work=$out/work
rm -rf "$work" && mkdir -p "$work" "$out/include"
cargo run -q -p uniffi-bindgen -- generate --library target/aarch64-apple-ios/release/libtrailrider_ffi.a \
  --language swift --out-dir "$work"
# Xcode looks for module.modulemap by that name.
mv "$work/TrailRiderCoreFFI.modulemap" "$work/module.modulemap"
for file in include/TrailRiderCoreFFI.h include/module.modulemap TrailRiderCore.swift; do
  cmp -s "$work/${file#include/}" "$out/$file" || cp "$work/${file#include/}" "$out/$file"
done
rm -rf "$work" "$out/generated" "$out/TrailRiderCore.xcframework"
