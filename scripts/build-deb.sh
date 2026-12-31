#!/usr/bin/env bash
set -euo pipefail

VERSION="${VERSION:-0.1.0}"
ARCH="${ARCH:-amd64}"
PKG_NAME="talkie_${VERSION}_${ARCH}"
STAGE="/tmp/${PKG_NAME}"
DIST_DIR="$(pwd)/dist"
if [[ -f "${XDG_DATA_HOME:-$HOME/.local/share}/talkie/models/en-ru-uk.tzf" ]]; then
    MODELS_SRC="${XDG_DATA_HOME:-$HOME/.local/share}/talkie/models"
elif [[ -f "/usr/share/talkie/models/en-ru-uk.tzf" ]]; then
    MODELS_SRC="/usr/share/talkie/models"
else
    echo "Error: English model or silero_vad.onnx not found in ~/.local/share/talkie/models or /usr/share/talkie/models"
    exit 1
fi

echo "[build] Compiling talkie (release)..."
cargo build --release

rm -rf "$STAGE"
mkdir -p \
    "$STAGE/DEBIAN" \
    "$STAGE/usr/bin" \
    "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps" \
    "$STAGE/usr/share/talkie/models" \
    "$DIST_DIR"

install -m 755 target/release/talkie "$STAGE/usr/bin/talkie"
install -m 755 talkie-pill "$STAGE/usr/bin/talkie-pill"
install -m 755 talkie-gui "$STAGE/usr/bin/talkie-gui"
install -m 644 talkie.desktop "$STAGE/usr/share/applications/talkie.desktop"
install -m 644 icons/talkie.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/talkie.svg"
install -m 644 "$MODELS_SRC/en-ru-uk.tzf" "$STAGE/usr/share/talkie/models/en-ru-uk.tzf"
install -m 644 "$MODELS_SRC/silero_vad.onnx" "$STAGE/usr/share/talkie/models/silero_vad.onnx"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: talkie
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: parosh-sec <parosh-sec@users.noreply.github.com>
Depends: python3, python3-gi, gir1.2-gtk-4.0, wl-clipboard | xclip | xsel, pipewire-audio | alsa-utils
Recommends: ydotool, xdotool, libnotify-bin
Description: Ultra-lightweight offline voice-to-text dictation (TinyASR)
 Talkie is a tiny, 100% offline, CPU-only voice-to-text app powered by
 Telegram's TinyASR. Includes a 1.4 MB Rust engine, bundled English model,
 live animated floating listening pill, and a minimal GTK4 settings window.
EOF

chmod 755 "$STAGE/DEBIAN"
dpkg-deb --build --root-owner-group "$STAGE" "$DIST_DIR/${PKG_NAME}.deb"
rm -rf "$STAGE"

echo "[ok] Built: $DIST_DIR/${PKG_NAME}.deb"
ls -lh "$DIST_DIR/${PKG_NAME}.deb"
