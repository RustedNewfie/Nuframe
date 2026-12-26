#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

version="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
dist_dir="dist"
stage_root="target/dmg-stage"
icns_path="$stage_root/icon.icns"

rm -rf "$stage_root"
mkdir -p "$dist_dir" "$stage_root"

MOUNTED_DEV=""
CURRENT_RW_DMG=""
cleanup_mount() {
  if [[ -n "${MOUNTED_DEV:-}" ]]; then
    hdiutil detach "$MOUNTED_DEV" -force -quiet || true
    MOUNTED_DEV=""
  fi
  if [[ -n "${CURRENT_RW_DMG:-}" ]]; then
    rm -f "$CURRENT_RW_DMG"
    CURRENT_RW_DMG=""
  fi
}
trap cleanup_mount EXIT

echo "Building Nuframe v${version} for macOS (arm64 + x86_64)..."
cargo build --locked --release --target aarch64-apple-darwin
cargo build --locked --release --target x86_64-apple-darwin

lipo -create \
  "target/aarch64-apple-darwin/release/nuframe-comic-optimizer" \
  "target/x86_64-apple-darwin/release/nuframe-comic-optimizer" \
  -output "$stage_root/nuframe-universal"

# Build .icns from assets/icon.png
if [[ -f "assets/icon.png" ]]; then
  iconset_dir="$stage_root/icon.iconset"
  mkdir -p "$iconset_dir"
  for sz in 16 32 128 256 512; do
    sips -z "$sz" "$sz" "assets/icon.png" --out "$iconset_dir/icon_${sz}x${sz}.png" >/dev/null
    dbl=$((sz * 2))
    if [[ "$sz" -lt 512 ]]; then
      sips -z "$dbl" "$dbl" "assets/icon.png" --out "$iconset_dir/icon_${sz}x${sz}@2x.png" >/dev/null
    fi
  done
  sips -z 1024 1024 "assets/icon.png" --out "$iconset_dir/icon_512x512@2x.png" >/dev/null
  iconutil -c icns "$iconset_dir" -o "$icns_path"
fi

package_dmg() {
  local variant="$1"
  local src_bin="$2"
  local stage_dir="$stage_root/$variant"
  local app="$stage_dir/Nuframe.app"
  local dmg="$dist_dir/Nuframe-${version}-${variant}.dmg"

  rm -rf "$stage_dir" "$dmg"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp "$src_bin" "$app/Contents/MacOS/nuframe-comic-optimizer"
  chmod +x "$app/Contents/MacOS/nuframe-comic-optimizer"
  [[ -f "$icns_path" ]] && cp "$icns_path" "$app/Contents/Resources/icon.icns"

  cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Nuframe</string>
  <key>CFBundleDisplayName</key><string>Nuframe</string>
  <key>CFBundleIdentifier</key><string>io.github.rustednewfie.nuframe-comic-optimizer</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleExecutable</key><string>nuframe-comic-optimizer</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF

  codesign --force --deep --sign - "$app"
  ln -s /Applications "$stage_dir/Applications"
  mkdir -p "$stage_dir/.background"
  [[ -f "assets/dmg_background.png" ]] && cp "assets/dmg_background.png" "$stage_dir/.background/dmg_background.png"

  local rw_dmg="$stage_root/Nuframe-${version}-${variant}-rw.dmg"
  local mount_dir=""
  rm -f "$rw_dmg"

  if [[ -f "assets/dmg_background.png" ]]; then
    CURRENT_RW_DMG="$rw_dmg"
    hdiutil create -volname "Nuframe" -srcfolder "$stage_dir" -fs HFS+ -ov -format UDRW "$rw_dmg"
    local attach_out
    attach_out="$(hdiutil attach -readwrite -noverify -noautoopen "$rw_dmg")"
    MOUNTED_DEV="$(printf '%s\n' "$attach_out" | awk '/^\/dev\// {print $1; exit}')"
    mount_dir="$(printf '%s\n' "$attach_out" | awk -F'\t' '/\/Volumes\// {print $NF; exit}')"
    if [[ -n "$mount_dir" && -d "$mount_dir" ]]; then
      local vol_name vol_name_as
      vol_name="$(basename "$mount_dir")"
      vol_name_as="${vol_name//\\/\\\\}"
      vol_name_as="${vol_name_as//\"/\\\"}"
      sleep 1
      if ! osascript <<APPLESCRIPT
tell application "Finder"
  tell disk "${vol_name_as}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {100, 100, 760, 568}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 128
    set text size of viewOptions to 12
    set background picture of viewOptions to file ".background:dmg_background.png"
    set position of item "Nuframe.app" of container window to {176, 210}
    set position of item "Applications" of container window to {484, 210}
    close
    open
    update without registering applications
    delay 1
    close
  end tell
end tell
APPLESCRIPT
      then
        echo "Warning: Finder DMG layout customization skipped (headless session?)." >&2
      fi
      sync
    fi
    if [[ -n "$MOUNTED_DEV" ]]; then
      hdiutil detach "$MOUNTED_DEV" -quiet || hdiutil detach "$MOUNTED_DEV" -force -quiet
      MOUNTED_DEV=""
    fi
    hdiutil convert "$rw_dmg" -format UDZO -imagekey zlib-level=9 -ov -o "$dmg"
    rm -f "$rw_dmg"
    CURRENT_RW_DMG=""
  else
    hdiutil create -volname "Nuframe" -srcfolder "$stage_dir" -ov -format UDZO "$dmg"
  fi
  echo "Created $dmg"
}

package_dmg "universal" "$stage_root/nuframe-universal"
package_dmg "apple-silicon" "target/aarch64-apple-darwin/release/nuframe-comic-optimizer"
package_dmg "intel" "target/x86_64-apple-darwin/release/nuframe-comic-optimizer"
