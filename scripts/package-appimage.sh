#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "$0")/.." && pwd)"
APPDIR="$ROOT_DIR/target/appimage/AppDir"
OUTPUT="$ROOT_DIR/target/appimage/NexusFlow-$(uname -m).AppImage"
LINUXDEPLOY="${LINUXDEPLOY:-linuxdeploy}"

if ! command -v "$LINUXDEPLOY" >/dev/null 2>&1; then
    printf 'Missing linuxdeploy. Install linuxdeploy with AppImage output support and retry.\n' >&2
    exit 1
fi

cargo build --release --package nexusflow --manifest-path "$ROOT_DIR/Cargo.toml"

mkdir -p \
    "$APPDIR/usr/bin" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
    "$(dirname -- "$OUTPUT")"
cp "$ROOT_DIR/target/release/nexusflow" "$APPDIR/usr/bin/nexusflow"
cp "$ROOT_DIR/packaging/nexusflow.desktop" "$APPDIR/usr/share/applications/nexusflow.desktop"
cp "$ROOT_DIR/packaging/nexusflow.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/nexusflow.svg"

OUTPUT="$OUTPUT" "$LINUXDEPLOY" \
    --appdir "$APPDIR" \
    --desktop-file "$APPDIR/usr/share/applications/nexusflow.desktop" \
    --icon-file "$APPDIR/usr/share/icons/hicolor/scalable/apps/nexusflow.svg" \
    --output appimage

printf 'Created %s\n' "$OUTPUT"
