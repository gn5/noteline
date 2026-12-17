#!/bin/sh
# Builds the standalone tracker and wraps it in Noteline.app (so macOS treats it as a normal app), then opens it.
set -e
cd "$(dirname "$0")"
[ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust is not installed. Install it with:"
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  exit 1
fi
cargo build --release -p noteline-standalone ${MIDI_ONLY:+--no-default-features}   # MIDI_ONLY=1: without the built-in sounds
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' noteline-standalone/Cargo.toml)
APP=Noteline.app
rm -rf Tracker.app   # its name before 2026-12-17
# a Noteline already running would only be brought to the front by `open`, still the old build: quit it first
# (asked politely, so it leaves its quit autosave; then made to, if it hasn't gone within 3 s)
if [ -z "$NO_OPEN" ] && pgrep -x Noteline >/dev/null 2>&1; then
  osascript -e 'tell application id "com.guillaume.noteline" to quit' >/dev/null 2>&1 || true
  for _ in 1 2 3 4 5 6; do pgrep -x Noteline >/dev/null 2>&1 || break; sleep 0.5; done
  pkill -x Noteline 2>/dev/null || true
  sleep 0.3
fi
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS"
cp "${BIN:-target/release/noteline}" "$APP/Contents/MacOS/Noteline"   # BIN: another build (release-mac.sh: both Mac chips in one)
# the licences travel with the app: its own (MIT), the crates' (MIT) and the font's (SIL OFL)
mkdir -p "$APP/Contents/Resources"
cp LICENSE THIRD_PARTY_NOTICES.txt "$APP/Contents/Resources/"
# its icon (Dock, Spotlight, Finder, ⌘Tab): drawn by `cargo run --release -p noteline-core --example icon`
cp noteline-standalone/Noteline.icns noteline-standalone/NotelineDock.png "$APP/Contents/Resources/"   # .png: the running app's Dock tile
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Noteline</string>
  <key>CFBundleIdentifier</key><string>com.guillaume.noteline</string>
  <key>CFBundleExecutable</key><string>Noteline</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>Noteline</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
# a new bundle (and icon) for Spotlight and the Dock: Launch Services reads it again
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP" >/dev/null 2>&1 || true
[ -n "$NO_OPEN" ] && { echo "built $APP"; exit 0; }   # NO_OPEN=1: only build it (release-mac.sh)
open "$APP"
echo "Noteline is running. MIDI out: virtual port \"Noteline\"."
