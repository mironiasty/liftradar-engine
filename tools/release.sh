#!/usr/bin/env bash
# A release of the engine, v<version> on this repo's GitHub releases, for the apps to take instead of building
# the Rust core themselves. Builds on this Mac (an iOS build needs one) and uploads:
#   engine-apple-<version>.zip         the iPhone engine: engine.yml (apple/engine-release.yml), Sources, the core's
#                                      Swift bindings and C side (build/core) and its static library per SDK (lib/)
#   engine-<version>.aar, .pom, .module  the Android engine, eu.liftradar:engine:<version>, with the core's
#                                      libraries and Kotlin bindings in it
#   engine-<version>-host-macos-arm64.dylib  the core for this kind of Mac, for the Android apps' unit tests (JNA)
#   liftradar-engine-web-<version>.tgz  the web engine as an npm package (web/tools/pack.mjs)
#   viewer-<version>.tar.gz             the resort viewer for liftradar.eu (web/tools/viewer.mjs)
#   SHA256SUMS
# A release is of a commit on GitHub's main with nothing changed, and its tag is new:
#   tools/release.sh 0.1.0
#   tools/release.sh 0.1.0 --dry-run    build everything into dist/ and upload nothing
set -euo pipefail

version=${1:-}
dry=${2:-}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.]+)?$ ]] || { echo "release: give the version, e.g. tools/release.sh 0.1.0" >&2; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
tag="v$version"
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:$PATH"
studio_jbr="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
[ -z "${JAVA_HOME:-}" ] && [ -d "$studio_jbr" ] && export JAVA_HOME="$studio_jbr"
[ -z "${ANDROID_HOME:-}" ] && [ -d "$HOME/Library/Android/sdk" ] && export ANDROID_HOME="$HOME/Library/Android/sdk"

if [ "$dry" != "--dry-run" ]; then
  [ -z "$(git status --porcelain)" ] || { echo "release: commit everything first, a release is of a commit" >&2; exit 1; }
  git fetch -q origin
  git merge-base --is-ancestor HEAD origin/main || { echo "release: push the commit to main first" >&2; exit 1; }
  ! git ls-remote --exit-code --tags origin "$tag" >/dev/null || { echo "release: $tag is already released" >&2; exit 1; }
fi

dist=$root/dist
rm -rf "$dist" && mkdir -p "$dist"

echo "== iPhone"
apple/core.sh
stage=$(mktemp -d)/engine-apple
mkdir -p "$stage/build/core" "$stage/lib/ios" "$stage/lib/ios-sim"
cp apple/engine-release.yml "$stage/engine.yml"
cp -R apple/Sources "$stage/Sources"
cp -R apple/build/core/include apple/build/core/TrailRiderCore.swift "$stage/build/core/"
cp core/target/aarch64-apple-ios/release/libtrailrider_ffi.a "$stage/lib/ios/"
cp core/target/aarch64-apple-ios-sim/release/libtrailrider_ffi.a "$stage/lib/ios-sim/"
echo "$version" >"$stage/VERSION"
(cd "$(dirname "$stage")" && COPYFILE_DISABLE=1 zip -qrX "$dist/engine-apple-$version.zip" engine-apple)

echo "== Android"
(cd android && ./gradlew -q publishReleasePublicationToReleaseRepository -PengineVersion="$version")
cp android/build/repo/eu/liftradar/engine/"$version"/engine-"$version".{aar,pom,module} "$dist/"
(cd core && cargo build -q -p trailrider-ffi --release)
cp core/target/release/libtrailrider_ffi.dylib "$dist/engine-$version-host-macos-arm64.dylib"

echo "== Web"
(cd web && npm ci --silent && npm run pack --silent -- "$version" >/dev/null)
(cd web && npm run viewer --silent >/dev/null)
cp web/viewer.tar.gz "$dist/viewer-$version.tar.gz"

(cd "$dist" && shasum -a 256 * >SHA256SUMS)
cat "$dist/SHA256SUMS"
if [ "$dry" = "--dry-run" ]; then
  echo "release: built $tag into dist/, uploaded nothing"
  exit 0
fi
gh release create "$tag" "$dist"/* --target "$(git rev-parse HEAD)" --title "$tag" --generate-notes
echo "release: $tag is out"
