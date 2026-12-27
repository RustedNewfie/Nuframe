#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

cargo_ver="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
if [[ -z "$cargo_ver" ]]; then
  echo "ERROR: Could not parse version from Cargo.toml" >&2
  exit 1
fi

fail=0
check_contains() {
  local file="$1"
  local expected="$2"
  local label="$3"
  if [[ ! -f "$file" ]]; then
    echo "ERROR: Missing file: $file" >&2
    fail=1
    return
  fi
  if ! grep -Fq "$expected" "$file"; then
    echo "ERROR: $label out of sync in $file (expected '$expected')" >&2
    fail=1
  fi
}

check_contains "package.json" "\"version\": \"$cargo_ver\"" "package.json version"
check_contains "README.md" "v$cargo_ver" "README.md version reference"
check_contains "USER_GUIDE.md" "v$cargo_ver" "USER_GUIDE.md version reference"
check_contains "SKILL.md" "v$cargo_ver" "SKILL.md version reference"
check_contains "CHANGELOG.md" "## [$cargo_ver]" "CHANGELOG.md release heading"
check_contains "installer/windows/nuframe.iss" "#define AppVersion \"$cargo_ver\"" "Inno Setup AppVersion"
check_contains "installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.metainfo.xml" "<release version=\"$cargo_ver\"" "AppStream metainfo release entry"
check_contains "src/preview/nuframeEngine.ts" "export const APP_VERSION = '$cargo_ver';" "preview APP_VERSION"
check_contains "src/preview/AboutModal.tsx" "{tr.label_version} {APP_VERSION}" "AboutModal version label"
check_contains "src/preview/NuframePreview.tsx" "v{APP_VERSION}" "NuframePreview footer version"

for required in \
  "build.rs" \
  "assets/icon.ico" \
  "assets/icon.png" \
  "assets/dmg_background.png" \
  "scripts/build-windows.ps1" \
  "scripts/build-appimage.sh" \
  "scripts/build-universal.sh" \
  "installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.desktop" \
  "installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.metainfo.xml"; do
  if [[ ! -f "$required" ]]; then
    echo "ERROR: Missing required packaging file: $required" >&2
    fail=1
  fi
done

if [[ -f "Cargo.lock" ]]; then
  lock_ver="$(awk '
    $0 == "[[package]]" { in_pkg = 1; is_root = 0; next }
    in_pkg && $0 == "name = \"nuframe-comic-optimizer\"" { is_root = 1; next }
    in_pkg && is_root && $0 ~ /^version = / {
      gsub(/^version = "|"/, "", $0)
      print
      exit
    }
  ' Cargo.lock)"
  if [[ "$lock_ver" != "$cargo_ver" ]]; then
    echo "ERROR: Cargo.lock root version out of sync (got '$lock_ver', expected '$cargo_ver')" >&2
    fail=1
  fi
else
  echo "ERROR: Missing required lockfile: Cargo.lock (required for --locked Rust builds)" >&2
  fail=1
fi

if [[ -f "package-lock.json" ]]; then
  if command -v python3 >/dev/null 2>&1; then
    if ! python3 -c "import json, sys; d = json.load(open('package-lock.json')); v = sys.argv[1]; sys.exit(0 if d.get('version') == v and d.get('packages', {}).get('', {}).get('version') == v else 1)" "$cargo_ver"; then
      echo "ERROR: package-lock.json root version out of sync (expected '$cargo_ver')" >&2
      fail=1
    fi
  fi
else
  echo "ERROR: Missing required lockfile: package-lock.json (required for npm ci)" >&2
  fail=1
fi

for stray_lock in "bun.lock" "bun.lockb" "yarn.lock" "pnpm-lock.yaml"; do
  if [[ -e "$stray_lock" ]]; then
    echo "ERROR: Stray alternate JS lockfile present: $stray_lock (use package-lock.json only)" >&2
    fail=1
  fi
done

if [[ "$fail" -ne 0 ]]; then
  exit 1
fi

echo "OK: version $cargo_ver synced across Cargo.toml, Cargo.lock, package.json, package-lock.json, installer/windows/nuframe.iss, and docs."
