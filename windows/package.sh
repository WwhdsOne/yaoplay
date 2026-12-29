#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
export LC_ALL=C
out=target/release
version=$(cargo pkgid | sed 's/^.*[#@]//')
dest=$(mktemp -d "$out/bundle.XXXXXX")
trap 'rm -rf "$dest"' EXIT
cp "$out/yaoplay.exe" "$dest/YaoPlay.exe"
loader=$(find "$out/build" -ipath '*/x64/WebView2Loader.dll' -print -quit)
cp "$loader" "$dest/WebView2Loader.dll"
cp LICENSE "$dest/LICENSE.txt"
python scripts/notices.py "$dest/Licenses" x86_64-pc-windows-gnu
python windows/runtime.py "$dest" "$(cygpath -m "$MINGW_PREFIX")"
zip="$PWD/$out/YaoPlay-v$version-windows-x64.zip"
rm -f "$zip"
(cd "$dest" && zip -qr "$zip" .)
echo "$zip"
