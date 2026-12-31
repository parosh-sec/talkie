#!/usr/bin/env bash
set -euo pipefail

MODELS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/talkie/models"
BIN_DIR="$HOME/.local/bin"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
HF_BASE="https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"
HOTKEY="${1:-<Control><Shift>space}"
WITH_HINDI="${WITH_HINDI:-0}"

mkdir -p "$MODELS_DIR" "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

download_gz() {
    local name="$1"
    local out="$MODELS_DIR/${name%.gz}"
    if [[ -f "$out" ]]; then
        echo "[ok] Already installed: $out"
        return
    fi
    echo "[dl] Downloading $name..."
    curl -fsSL "$HF_BASE/$name" | gzip -d > "$out"
    echo "[ok] Extracted: $out"
}

download_gz "en-ru-uk.tzf.gz"
download_gz "silero_vad.onnx.gz"
if [[ "$WITH_HINDI" == "1" ]]; then
    download_gz "hi-mr-ur.tzf.gz"
fi

echo "[build] Compiling talkie (release)..."
cargo build --release

echo "[setup] Installing CLI, GUI launcher, desktop entry & registering hotkey ($HOTKEY)..."
./target/release/talkie setup --hotkey "$HOTKEY"
install -m 755 ./talkie-gui "$BIN_DIR/talkie-gui"
install -m 755 ./talkie-pill "$BIN_DIR/talkie-pill"
install -m 644 ./icons/talkie.svg "$ICON_DIR/talkie.svg"
sed "s|Exec=talkie-gui|Exec=$BIN_DIR/talkie-gui|" ./talkie.desktop > "$APP_DIR/talkie.desktop"
echo "[ok] Installed app launcher: $APP_DIR/talkie.desktop"
echo "Launch 'Talkie' from your app menu or run: $BIN_DIR/talkie-gui"
