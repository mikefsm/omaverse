#!/usr/bin/env bash
# Build omaverse on a Mac and put Omaverse.app in ~/Applications.
#
# GTK and the rest come from Homebrew and stay there: the app made here runs
# on this Mac, and is not something to hand to a Mac without them.
set -euo pipefail
cd "$(dirname "$0")"

if [ "$(uname -s)" != Darwin ]; then
  echo "This is the macOS installer. On Linux, run ./install.sh." >&2
  exit 1
fi
if ! command -v brew >/dev/null; then
  echo "Homebrew is needed for GTK: see https://brew.sh" >&2
  exit 1
fi

echo "Installing what omaverse is built on..."
brew install gtk4 libadwaita enchant adwaita-icon-theme pkg-config librsvg
command -v cargo >/dev/null || brew install rust

echo "Building..."
cargo build --release

APP="${HOME}/Applications/Omaverse.app"
rm -rf "${APP}"
mkdir -p "${APP}/Contents/MacOS" "${APP}/Contents/Resources"

# The face a sermon is written in, IBM Plex Mono, under the Open Font License.
mkdir -p "${HOME}/Library/Fonts"
cp fonts/*.ttf "${HOME}/Library/Fonts/" 2>/dev/null || true
install -m755 target/release/omaverse "${APP}/Contents/MacOS/omaverse-bin"

# Started from the Finder an app is given almost no environment, so say where
# Homebrew keeps the things GTK looks up as it runs.
BREW="$(brew --prefix)"
cat > "${APP}/Contents/MacOS/omaverse" <<EOF
#!/bin/sh
export PATH="${BREW}/bin:/usr/bin:/bin:\${PATH}"
export XDG_DATA_DIRS="${BREW}/share:\${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "\$(dirname "\$0")/omaverse-bin" "\$@"
EOF
chmod 755 "${APP}/Contents/MacOS/omaverse"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cat > "${APP}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Omaverse</string>
  <key>CFBundleDisplayName</key><string>Omaverse</string>
  <key>CFBundleIdentifier</key><string>org.mikefsm.omaverse</string>
  <key>CFBundleExecutable</key><string>omaverse</string>
  <key>CFBundleIconFile</key><string>omaverse</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

# The icon, if it can be made. The app works without one.
if command -v rsvg-convert >/dev/null && command -v iconutil >/dev/null; then
  SET="$(mktemp -d)/omaverse.iconset"
  mkdir -p "${SET}"
  for size in 16 32 128 256 512; do
    rsvg-convert -w "${size}" -h "${size}" data/org.mikefsm.omaverse.svg -o "${SET}/icon_${size}x${size}.png"
    rsvg-convert -w "$((size * 2))" -h "$((size * 2))" data/org.mikefsm.omaverse.svg -o "${SET}/icon_${size}x${size}@2x.png"
  done
  iconutil -c icns "${SET}" -o "${APP}/Contents/Resources/omaverse.icns" || true
fi

echo "Installed ${APP}"
echo "Open it from Launchpad or the Finder, or run: open \"${APP}\""
