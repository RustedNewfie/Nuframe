#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

# Hybrid logging (unified across the Nu* companions): always print the
# useful facts — architecture, signing, artifact paths, sizes and SHA-256 —
# plus cargo's per-crate Compiling/Finished lines for each architecture,
# but suppress other tool chatter and hdiutil deprecation warnings. Set
# VERBOSE=1 to show the full output of every tool, warnings included. Real
# errors are shown in both modes.
VERBOSE="${VERBOSE:-0}"

log() {
  printf '==> %s\n' "$*"
}

# Run a command quietly unless VERBOSE=1: stdout is dropped and stderr is
# shown only when the command fails.
run_quiet() {
  if [[ "$VERBOSE" == "1" ]]; then
    "$@"
    return
  fi
  local tmp_err rc=0
  tmp_err="$(mktemp)"
  "$@" >/dev/null 2>"$tmp_err" || rc=$?
  if [[ "$rc" -ne 0 ]]; then
    cat "$tmp_err" >&2
  fi
  rm -f "$tmp_err"
  return "$rc"
}

# Cargo build: stream cargo's Compiling/Finished lines live (per crate and
# architecture) so a long compile shows progress, but suppress the rest of
# cargo's chatter unless VERBOSE=1. The full output is kept aside and shown
# when the build fails, so real errors keep their context. Cargo's exit
# code is preserved (PIPESTATUS[0], not the filter's).
run_cargo_build() {
  if [[ "$VERBOSE" == "1" ]]; then
    "$@"
    return
  fi
  local tmp_err rc=0
  tmp_err="$(mktemp)"
  "$@" 2>&1 | tee "$tmp_err" | grep --line-buffered -E '^[[:space:]]*(Compiling|Finished)([[:space:]]|$)' >&2 || rc=${PIPESTATUS[0]}
  if [[ "$rc" -ne 0 ]]; then
    cat "$tmp_err" >&2
  fi
  rm -f "$tmp_err"
  return "$rc"
}

# Like run_quiet, but for non-fatal steps whose failure the caller already
# reports itself: stderr stays hidden unless VERBOSE=1.
run_optional() {
  if [[ "$VERBOSE" == "1" ]]; then
    "$@"
    return
  fi
  "$@" >/dev/null 2>&1
}

# hdiutil wrapper: like run_quiet, but also strips macOS deprecation
# advisory notices from stderr, and passes stdout through for `attach`
# (the caller parses the device node and mount point from it). In VERBOSE
# mode everything is shown, including attach output (echoed to stderr so
# the caller's stdout capture still parses).
run_hdiutil() {
  if [[ "$VERBOSE" == "1" ]]; then
    if [[ "${1:-}" == "attach" ]]; then
      local tmp_out rc=0
      tmp_out="$(mktemp)"
      hdiutil "$@" >"$tmp_out" || rc=$?
      cat "$tmp_out" >&2
      cat "$tmp_out"
      rm -f "$tmp_out"
      return "$rc"
    fi
    hdiutil "$@"
    return
  fi
  local tmp_out tmp_err rc=0
  tmp_out="$(mktemp)"
  tmp_err="$(mktemp)"
  hdiutil "$@" >"$tmp_out" 2>"$tmp_err" || rc=$?
  if [[ "$rc" -ne 0 ]]; then
    cat "$tmp_out" >&2
    grep -Ev 'is deprecated|hdiutil: WARNING' "$tmp_err" >&2 || true
  elif [[ "${1:-}" == "attach" ]]; then
    cat "$tmp_out"
  fi
  rm -f "$tmp_out" "$tmp_err"
  return "$rc"
}

file_size() {
  # macOS stat first, GNU stat as fallback.
  stat -f%z "$1" 2>/dev/null || stat -c%s "$1"
}

sha256_of() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  elif command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  fi
}

# Log an artifact's path, size and SHA-256. Best-effort: reporting must
# never fail an otherwise successful build.
report_artifact() {
  local label="$1" path="$2" size sha
  size="$(file_size "$path" 2>/dev/null || true)"
  sha="$(sha256_of "$path" 2>/dev/null || true)"
  log "$label: $path (${size:-unknown} bytes${sha:+, sha256 $sha})"
}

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
    run_hdiutil detach "$MOUNTED_DEV" -force || true
    MOUNTED_DEV=""
  fi
  if [[ -n "${CURRENT_RW_DMG:-}" ]]; then
    rm -f "$CURRENT_RW_DMG"
    CURRENT_RW_DMG=""
  fi
}
trap cleanup_mount EXIT

log "Building Nuframe v${version} for macOS (arm64 + x86_64), DMGs in $dist_dir/ (VERBOSE=$VERBOSE; set VERBOSE=1 for full tool output)"
log "Building aarch64-apple-darwin (arm64)..."
run_cargo_build cargo build --locked --release --target aarch64-apple-darwin
report_artifact "arm64 binary" "target/aarch64-apple-darwin/release/nuframe-comic-optimizer"
log "Building x86_64-apple-darwin (x86_64)..."
run_cargo_build cargo build --locked --release --target x86_64-apple-darwin
report_artifact "x86_64 binary" "target/x86_64-apple-darwin/release/nuframe-comic-optimizer"

log "Creating universal binary (arm64 + x86_64) with lipo..."
run_quiet lipo -create \
  "target/aarch64-apple-darwin/release/nuframe-comic-optimizer" \
  "target/x86_64-apple-darwin/release/nuframe-comic-optimizer" \
  -output "$stage_root/nuframe-universal"
report_artifact "universal binary" "$stage_root/nuframe-universal"

# Build .icns from assets/icon.png
if [[ -f "assets/icon.png" ]]; then
  log "Building $icns_path from assets/icon.png..."
  iconset_dir="$stage_root/icon.iconset"
  mkdir -p "$iconset_dir"
  for sz in 16 32 128 256 512; do
    run_quiet sips -z "$sz" "$sz" "assets/icon.png" --out "$iconset_dir/icon_${sz}x${sz}.png"
    dbl=$((sz * 2))
    if [[ "$sz" -lt 512 ]]; then
      run_quiet sips -z "$dbl" "$dbl" "assets/icon.png" --out "$iconset_dir/icon_${sz}x${sz}@2x.png"
    fi
  done
  run_quiet sips -z 1024 1024 "assets/icon.png" --out "$iconset_dir/icon_512x512@2x.png"
  run_quiet iconutil -c icns "$iconset_dir" -o "$icns_path"
fi

package_dmg() {
  local variant="$1"
  local src_bin="$2"
  local stage_dir="$stage_root/$variant"
  local app="$stage_dir/Nuframe.app"
  local dmg="$dist_dir/Nuframe-${version}-${variant}.dmg"
  local arch
  case "$variant" in
    universal) arch="arm64 + x86_64" ;;
    apple-silicon) arch="arm64 (aarch64-apple-darwin)" ;;
    intel) arch="x86_64 (x86_64-apple-darwin)" ;;
    *) arch="$variant" ;;
  esac
  log "Packaging $variant DMG ($arch) from $src_bin -> $dmg"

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
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <!-- Declare all 44 UI languages (Language::ALL in src/i18n/mod.rs, same order)
       so macOS system panels and the per-app language setting can match them;
       without this, macOS treats the bundle as English-only. -->
  <key>CFBundleLocalizations</key>
  <array>
    <string>en</string>
    <string>es</string>
    <string>fr</string>
    <string>pt</string>
    <string>de</string>
    <string>tr</string>
    <string>pl</string>
    <string>cs</string>
    <string>sv</string>
    <string>fi</string>
    <string>nb</string>
    <string>da</string>
    <string>sk</string>
    <string>sl</string>
    <string>hr</string>
    <string>it</string>
    <string>nl</string>
    <string>hu</string>
    <string>ro</string>
    <string>lt</string>
    <string>lv</string>
    <string>et</string>
    <string>is</string>
    <string>ca</string>
    <string>eu</string>
    <string>gl</string>
    <string>cy</string>
    <string>ga</string>
    <string>mt</string>
    <string>sq</string>
    <string>vi</string>
    <string>id</string>
    <string>ms</string>
    <string>fil</string>
    <string>sw</string>
    <string>uk</string>
    <string>bg</string>
    <string>sr</string>
    <string>ru</string>
    <string>be</string>
    <string>mk</string>
    <string>el</string>
    <string>hy</string>
    <string>ka</string>
  </array>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Comic book archive</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>cbz</string>
        <string>cbr</string>
        <string>cb7</string>
        <string>cbt</string>
      </array>
      <key>LSItemContentTypes</key>
      <array>
        <string>io.github.rustednewfie.nuframe.cbz</string>
        <string>io.github.rustednewfie.nuframe.cbr</string>
        <string>io.github.rustednewfie.nuframe.cb7</string>
        <string>io.github.rustednewfie.nuframe.cbt</string>
      </array>
    </dict>
  </array>
  <key>UTExportedTypeDeclarations</key>
  <array>
    <dict>
      <key>UTTypeIdentifier</key><string>io.github.rustednewfie.nuframe.cbz</string>
      <key>UTTypeDescription</key><string>Comic book archive (ZIP)</string>
      <key>UTTypeConformsTo</key>
      <array><string>public.archive</string><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key>
        <array><string>cbz</string></array>
        <key>public.mime-type</key>
        <array><string>application/vnd.comicbook+zip</string></array>
      </dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>io.github.rustednewfie.nuframe.cbr</string>
      <key>UTTypeDescription</key><string>Comic book archive (RAR)</string>
      <key>UTTypeConformsTo</key>
      <array><string>public.archive</string><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key>
        <array><string>cbr</string></array>
        <key>public.mime-type</key>
        <array><string>application/vnd.comicbook-rar</string></array>
      </dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>io.github.rustednewfie.nuframe.cb7</string>
      <key>UTTypeDescription</key><string>Comic book archive (7z)</string>
      <key>UTTypeConformsTo</key>
      <array><string>public.archive</string><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key>
        <array><string>cb7</string></array>
      </dict>
    </dict>
    <dict>
      <key>UTTypeIdentifier</key><string>io.github.rustednewfie.nuframe.cbt</string>
      <key>UTTypeDescription</key><string>Comic book archive (TAR)</string>
      <key>UTTypeConformsTo</key>
      <array><string>public.archive</string><string>public.data</string></array>
      <key>UTTypeTagSpecification</key>
      <dict>
        <key>public.filename-extension</key>
        <array><string>cbt</string></array>
      </dict>
    </dict>
  </array>
</dict></plist>
EOF

  log "Signing $app (ad-hoc, codesign --sign -)..."
  run_quiet codesign --force --deep --sign - "$app"
  ln -s /Applications "$stage_dir/Applications"
  mkdir -p "$stage_dir/.background"
  [[ -f "assets/dmg_background.png" ]] && cp "assets/dmg_background.png" "$stage_dir/.background/dmg_background.png"

  local rw_dmg="$stage_root/Nuframe-${version}-${variant}-rw.dmg"
  local mount_dir=""
  rm -f "$rw_dmg"

  if [[ -f "assets/dmg_background.png" ]]; then
    CURRENT_RW_DMG="$rw_dmg"
    run_hdiutil create -volname "Nuframe" -srcfolder "$stage_dir" -fs HFS+ -ov -format UDRW "$rw_dmg"
    local attach_out
    attach_out="$(run_hdiutil attach -readwrite -noverify -noautoopen "$rw_dmg")"
    MOUNTED_DEV="$(printf '%s\n' "$attach_out" | awk '/^\/dev\// {print $1; exit}')"
    mount_dir="$(printf '%s\n' "$attach_out" | awk -F'\t' '/\/Volumes\// {print $NF; exit}')"
    if [[ -n "$mount_dir" && -d "$mount_dir" ]]; then
      local vol_name vol_name_as
      vol_name="$(basename "$mount_dir")"
      vol_name_as="${vol_name//\\/\\\\}"
      vol_name_as="${vol_name_as//\"/\\\"}"
      sleep 1
      if ! run_optional osascript <<APPLESCRIPT
tell application "Finder"
  tell disk "${vol_name_as}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {100, 100, 760, 568}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 96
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
      run_hdiutil detach "$MOUNTED_DEV" || run_hdiutil detach "$MOUNTED_DEV" -force
      MOUNTED_DEV=""
    fi
    run_hdiutil convert "$rw_dmg" -format UDZO -imagekey zlib-level=9 -ov -o "$dmg"
    rm -f "$rw_dmg"
    CURRENT_RW_DMG=""
  else
    run_hdiutil create -volname "Nuframe" -srcfolder "$stage_dir" -ov -format UDZO "$dmg"
  fi
  report_artifact "Created $variant DMG" "$dmg"
}

package_dmg "universal" "$stage_root/nuframe-universal"
package_dmg "apple-silicon" "target/aarch64-apple-darwin/release/nuframe-comic-optimizer"
package_dmg "intel" "target/x86_64-apple-darwin/release/nuframe-comic-optimizer"

log "Done: universal, apple-silicon and intel DMGs are in $dist_dir/"
