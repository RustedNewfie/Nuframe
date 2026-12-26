#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

arch="$(uname -m)"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch)
      if [[ $# -lt 2 || -z "${2:-}" ]]; then
        echo "ERROR: --arch requires a value (x86_64 or aarch64)" >&2
        exit 1
      fi
      arch="$2"
      shift 2
      ;;
    *)
      echo "ERROR: Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

case "$arch" in
  x86_64)
    appimagetool_sha256="ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0"
    ;;
  aarch64)
    appimagetool_sha256="f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158"
    ;;
  *) echo "ERROR: Unsupported Linux arch: $arch" >&2; exit 1 ;;
esac

host_arch="$(uname -m)"
if [[ "$host_arch" != "$arch" ]]; then
  echo "ERROR: Requested --arch '$arch' does not match host architecture '$host_arch'; cross-compilation is not configured." >&2
  exit 1
fi

appimagetool_version="1.9.1"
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
export XDG_DATA_DIRS="$HERE/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "$HERE/usr/bin/nuframe-comic-optimizer" "$@"
EOF
chmod +x "$appdir/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
  ARCH="$arch" appimagetool "$appdir" "$out_appimage"
else
  # Download pinned official appimagetool release and verify SHA-256 before execution
  tool_url="https://github.com/AppImage/appimagetool/releases/download/${appimagetool_version}/appimagetool-${arch}.AppImage"
  tool_bin="target/appimagetool-${appimagetool_version}-${arch}.AppImage"
  tool_tmp="${tool_bin}.tmp"
  if [[ ! -f "$tool_bin" ]]; then
    curl -fsSL "$tool_url" -o "$tool_tmp"
    if ! echo "${appimagetool_sha256}  ${tool_tmp}" | sha256sum -c -; then
      rm -f "$tool_tmp"
      echo "ERROR: SHA-256 verification failed for ${tool_url}" >&2
      exit 1
    fi
    mv "$tool_tmp" "$tool_bin"
  elif ! echo "${appimagetool_sha256}  ${tool_bin}" | sha256sum -c -; then
    rm -f "$tool_bin"
    echo "ERROR: Cached ${tool_bin} failed SHA-256 verification and was removed" >&2
    exit 1
  fi
  chmod +x "$tool_bin"
  ARCH="$arch" "$tool_bin" --appimage-extract-and-run "$appdir" "$out_appimage"
fi

echo "Created $out_appimage"
