#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
APP_ID="com.cascade.files"
RUNTIME="org.gnome.Platform"
SDK="org.gnome.Sdk"
BRANCH="50"
ARCH="$(uname -m)"
VERSION="$(node -p "require('${ROOT_DIR}/package.json').version")"

BIN_PATH="$ROOT_DIR/src-tauri/target/release/cascade-files"
OUT_DIR="$ROOT_DIR/src-tauri/target/release/bundle/flatpak"
OUT_FILE="$OUT_DIR/Cascade_${VERSION}_${ARCH}.flatpak"

if [[ ! -x "$BIN_PATH" ]]; then
  echo "Binário release não encontrado em $BIN_PATH. Compile antes com: npm run tauri build -- --bundles deb" >&2
  exit 1
fi

WORK_DIR="$(mktemp -d /tmp/cascade-flatpak-XXXXXX)"
trap 'rm -rf "$WORK_DIR"' EXIT

BUILD_DIR="$WORK_DIR/build"
REPO_DIR="$WORK_DIR/repo"

flatpak build-init "$BUILD_DIR" "$APP_ID" "$SDK" "$RUNTIME" "$BRANCH"

install -Dm755 "$BIN_PATH" "$BUILD_DIR/files/bin/cascade-files"
install -Dm644 "$ROOT_DIR/packaging/flatpak/com.cascade.files.desktop" \
  "$BUILD_DIR/files/share/applications/${APP_ID}.desktop"
install -Dm644 "$ROOT_DIR/packaging/flatpak/com.cascade.files.metainfo.xml" \
  "$BUILD_DIR/files/share/metainfo/${APP_ID}.metainfo.xml"

install -Dm644 "$ROOT_DIR/src-tauri/icons/32x32.png" \
  "$BUILD_DIR/files/share/icons/hicolor/32x32/apps/${APP_ID}.png"
install -Dm644 "$ROOT_DIR/src-tauri/icons/64x64.png" \
  "$BUILD_DIR/files/share/icons/hicolor/64x64/apps/${APP_ID}.png"
install -Dm644 "$ROOT_DIR/src-tauri/icons/128x128.png" \
  "$BUILD_DIR/files/share/icons/hicolor/128x128/apps/${APP_ID}.png"
install -Dm644 "$ROOT_DIR/src-tauri/icons/128x128@2x.png" \
  "$BUILD_DIR/files/share/icons/hicolor/256x256/apps/${APP_ID}.png"
install -Dm644 "$ROOT_DIR/src-tauri/icons/icon.png" \
  "$BUILD_DIR/files/share/icons/hicolor/512x512/apps/${APP_ID}.png"
install -Dm644 "$ROOT_DIR/packaging/cascade-files-symbolic.svg" \
  "$BUILD_DIR/files/share/icons/hicolor/symbolic/apps/${APP_ID}-symbolic.svg"

flatpak build-finish "$BUILD_DIR" \
  --command=cascade-files \
  --share=ipc \
  --share=network \
  --socket=wayland \
  --socket=fallback-x11 \
  --device=dri \
  --filesystem=host \
  --filesystem=xdg-run/gvfs \
  --talk-name=org.freedesktop.Flatpak \
  --talk-name=org.gtk.vfs.*

flatpak build-export "$REPO_DIR" "$BUILD_DIR"
mkdir -p "$OUT_DIR"
flatpak build-bundle "$REPO_DIR" "$OUT_FILE" "$APP_ID"

ls -lh "$OUT_FILE"
