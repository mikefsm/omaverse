#!/usr/bin/env bash
# Install omaverse for the current user.
set -euo pipefail
cd "$(dirname "$0")"

APP=org.mikefsm.omaverse
BIN="${HOME}/.local/bin"
APPS="${HOME}/.local/share/applications"
ICONS="${HOME}/.local/share/icons/hicolor/scalable/apps"
META="${HOME}/.local/share/metainfo"

echo "Building..."
cargo build --release

install -Dm755 target/release/omaverse "${BIN}/omaverse"
install -Dm644 "data/${APP}.desktop" "${APPS}/${APP}.desktop"
install -Dm644 "data/${APP}.svg"     "${ICONS}/${APP}.svg"
install -Dm644 "data/${APP}.metainfo.xml" "${META}/${APP}.metainfo.xml"

# The face a sermon is written in, IBM Plex Mono, under the Open Font License.
FONTS="${HOME}/.local/share/fonts/omaverse"
for font in fonts/*.ttf; do
  install -Dm644 "${font}" "${FONTS}/$(basename "${font}")"
done
fc-cache -f "${FONTS}" 2>/dev/null || true

update-desktop-database "${APPS}" 2>/dev/null || true
gtk4-update-icon-cache -qtf "${HOME}/.local/share/icons/hicolor" 2>/dev/null \
  || gtk-update-icon-cache -qtf "${HOME}/.local/share/icons/hicolor" 2>/dev/null \
  || true

echo "Installed:"
echo "  ${BIN}/omaverse"
echo "  ${APPS}/${APP}.desktop"
echo "  ${ICONS}/${APP}.svg"
echo "  ${META}/${APP}.metainfo.xml"

case ":${PATH}:" in
  *":${BIN}:"*) ;;
  *) echo; echo "Note: ${BIN} is not on your PATH, so 'omaverse' will not run from a shell." ;;
esac
