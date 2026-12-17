#!/bin/sh
# Builds the VST3 plugin, wraps it as Noteline.vst3 and installs it for this user
# (~/Library/Audio/Plug-Ins/VST3). Rescan plugins in the host afterwards.
set -e
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/cargo" ]; then PATH="$HOME/.cargo/bin:$PATH"; else
    echo "Rust is not installed. Install it with:"
    echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
  fi
fi
cargo build --release -p noteline-vst3 ${MIDI_ONLY:+--no-default-features}   # MIDI_ONLY=1: without the built-in sounds
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' noteline-vst3/Cargo.toml)
B=target/Noteline.vst3
rm -rf "$B"
mkdir -p "$B/Contents/MacOS"
cp "${BIN:-target/release/libnoteline_vst3.dylib}" "$B/Contents/MacOS/Noteline"
cat > "$B/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDevelopmentRegion</key><string>English</string>
  <key>CFBundleExecutable</key><string>Noteline</string>
  <key>CFBundleIdentifier</key><string>com.guillaume.noteline.vst3</string>
  <key>CFBundleName</key><string>Noteline</string>
  <key>CFBundlePackageType</key><string>BNDL</string>
  <key>CFBundleIconFile</key><string>Noteline</string>
  <key>CFBundleSignature</key><string>????</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
</dict></plist>
PLIST
printf 'BNDL????' > "$B/Contents/PkgInfo"
# the licences travel with the plugin: its own (MIT) and the font's (SIL OFL), before signing
mkdir -p "$B/Contents/Resources"
cp LICENSE THIRD_PARTY_NOTICES.txt "$B/Contents/Resources/"
cp noteline-standalone/Noteline.icns "$B/Contents/Resources/"   # its icon in Finder
[ -n "$NO_INSTALL" ] && { echo "built $B"; exit 0; }   # NO_INSTALL=1: only build it, unsigned (release-mac.sh signs it)
codesign --force --sign - "$B" 2>/dev/null || echo "(codesign failed; the plugin may still load)"
DEST="$HOME/Library/Audio/Plug-Ins/VST3"
mkdir -p "$DEST"
rm -rf "$DEST/Noteline.vst3" "$DEST/Tracker.vst3"   # Tracker.vst3: its name before 2026-12-17, the same plugin
cp -R "$B" "$DEST/"
echo "Installed $DEST/Noteline.vst3 — rescan plugins in your host."
