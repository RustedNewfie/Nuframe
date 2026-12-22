#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

version="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
dist_dir="dist"
stage_root="target/dmg-stage"
icns_path="$stage_root/icon.icns"

rm -rf "$stage_root"
mkdir -p "$dist_dir" "$stage_root"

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
  cp "assets/icon.png" "$iconset_dir/icon_512x512@2x.png"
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

  hdiutil create -volname "Nuframe" -srcfolder "$stage_dir" -ov -format UDZO "$dmg"
  echo "Created $dmg"
}

package_dmg "universal" "$stage_root/nuframe-universal"
package_dmg "apple-silicon" "target/aarch64-apple-darwin/release/nuframe-comic-optimizer"
package_dmg "intel" "target/x86_64-apple-darwin/release/nuframe-comic-optimizer"
