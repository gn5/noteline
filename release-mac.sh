#!/bin/sh
# Makes the files for a GitHub release: Noteline.app and Noteline.vst3 for both Mac chips (Apple silicon and Intel),
# zipped in dist/ with a FIRST-OPEN.txt saying how to open them.
#
# Noteline is free and not signed by Apple: the bundles are signed ad hoc, so macOS asks once before opening them
# (FIRST-OPEN.txt and the README say how). Needs the Intel target once: rustup target add x86_64-apple-darwin
#
# Optional, only with a paid Apple Developer ID: IDENTITY="Developer ID Application: …" and a notarytool keychain
# profile (PROFILE, default "noteline") sign, notarize and staple them instead, and macOS then opens them without asking.
set -e
cd "$(dirname "$0")"
[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' noteline-standalone/Cargo.toml)
PROFILE=${PROFILE:-noteline}
IDENTITY=${IDENTITY:-}
DIST=dist
# what SETUP shows as the app's page: the release's, not a commit of the repository it is built in (build.rs)
export NOTELINE_RELEASE_PAGE="https://github.com/gn5/noteline/releases/tag/v$VERSION"
rm -rf "$DIST" && mkdir -p "$DIST" target/universal

# both chips, one binary each (lipo). This Mac's folders are not written into them (crates name their files in messages)
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=noteline" \
    cargo build --release --target $t -p noteline-standalone -p noteline-vst3
done
lipo -create -output target/universal/noteline target/aarch64-apple-darwin/release/noteline target/x86_64-apple-darwin/release/noteline
lipo -create -output target/universal/libnoteline_vst3.dylib \
  target/aarch64-apple-darwin/release/libnoteline_vst3.dylib target/x86_64-apple-darwin/release/libnoteline_vst3.dylib
install_name_tool -id @rpath/Noteline target/universal/libnoteline_vst3.dylib 2>/dev/null   # (its name was the folder it was built in)
for f in target/universal/noteline target/universal/libnoteline_vst3.dylib; do
  ! grep -aqF "$HOME" "$f" || { echo "$f names a folder of this Mac" >&2; exit 1; }
done
BIN=target/universal/noteline NO_OPEN=1 ./run-mac.sh
BIN=target/universal/libnoteline_vst3.dylib NO_INSTALL=1 ./build-vst3-mac.sh

# The app hosts Audio Units in its own process: under the hardened runtime that needs plugins signed by others allowed in.
cat > target/universal/app.entitlements <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>com.apple.security.cs.disable-library-validation</key><true/>
</dict></plist>
PLIST

if [ -z "$IDENTITY" ]; then
  echo "Signing ad hoc (free): macOS asks once before opening them, as FIRST-OPEN.txt says."
  codesign --force --deep --sign - Noteline.app
  codesign --force --sign - target/Noteline.vst3
else
  echo "Signing with: $IDENTITY"
  codesign --force --options runtime --timestamp --entitlements target/universal/app.entitlements --sign "$IDENTITY" Noteline.app
  codesign --force --options runtime --timestamp --sign "$IDENTITY" target/Noteline.vst3
fi
codesign --verify --strict Noteline.app && codesign --verify --strict target/Noteline.vst3

zip_it() {   # the bundle and FIRST-OPEN.txt side by side in the zip
  rm -rf target/zip && mkdir -p target/zip && cp -R "$1" noteline-standalone/FIRST-OPEN.txt target/zip/
  (cd target/zip && zip -qry "../../$2" .)
}
zip_it Noteline.app "$DIST/Noteline-$VERSION-mac.zip"
zip_it target/Noteline.vst3 "$DIST/Noteline-$VERSION-vst3-mac.zip"

if [ -n "$IDENTITY" ]; then
  for z in "$DIST"/*.zip; do
    echo "Notarizing $z (a few minutes)…"
    xcrun notarytool submit "$z" --keychain-profile "$PROFILE" --wait
  done
  # the ticket goes into the bundles themselves (so they open offline too), then zipped again
  xcrun stapler staple Noteline.app
  xcrun stapler staple target/Noteline.vst3
  rm -f "$DIST"/*.zip
  zip_it Noteline.app "$DIST/Noteline-$VERSION-mac.zip"
  zip_it target/Noteline.vst3 "$DIST/Noteline-$VERSION-vst3-mac.zip"
  spctl --assess --type execute Noteline.app && echo "Gatekeeper accepts Noteline.app"
fi
( cd "$DIST" && shasum -a 256 *.zip > SHA256SUMS )
ls -l "$DIST"
