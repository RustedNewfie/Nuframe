#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

arch="$(uname -m)"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch)
      arch="${2:-}"
      shift 2
      ;;
    *)
      echo "ERROR: Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

case "$arch" in
  x86_64|aarch64) ;;
  *) echo "ERROR: Unsupported Linux arch: $arch" >&2; exit 1 ;;
esac

version="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
cargo build --locked --release

appdir="target/AppDir"
out_appimage="dist/Nuframe-${version}-linux-${arch}.AppImage"
rm -rf "$appdir" "$out_appimage"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/512x512/apps" "$appdir/usr/share/metainfo" dist

cp target/release/nuframe-comic-optimizer "$appdir/usr/bin/nuframe-comic-optimizer"
cp installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.desktop "$appdir/usr/share/applications/"
cp installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.metainfo.xml "$appdir/usr/share/metainfo/"
cp assets/icon.png "$appdir/usr/share/icons/hicolor/512x512/apps/io.github.rustednewfie.nuframe-comic-optimizer.png"
ln -sf usr/share/applications/io.github.rustednewfie.nuframe-comic-optimizer.desktop "$appdir/"
ln -sf usr/share/icons/hicolor/512x512/apps/io.github.rustednewfie.nuframe-comic-optimizer.png "$appdir/io.github.rustednewfie.nuframe-comic-optimizer.png"

cat > "$appdir/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
exec "$HERE/usr/bin/nuframe-comic-optimizer" "$@"
EOF
chmod +x "$appdir/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
  ARCH="$arch" appimagetool "$appdir" "$out_appimage"
else
  # Download official appimagetool matching host arch when running in CI
  tool_url="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${arch}.AppImage"
  tool_bin="target/appimagetool-${arch}.AppImage"
  curl -fsSL "$tool_url" -o "$tool_bin"
  chmod +x "$tool_bin"
  ARCH="$arch" "$tool_bin" --appimage-extract-and-run "$appdir" "$out_appimage"
fi

echo "Created $out_appimage"
