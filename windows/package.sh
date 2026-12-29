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
# Microsoft.Web.WebView2 1.0.3800.47 x64, paired with the notices below.
echo "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5  $loader" | sha256sum --check --status
cp "$loader" "$dest/WebView2Loader.dll"
cp LICENSE "$dest/LICENSE.txt"
python scripts/notices.py "$dest/Licenses" x86_64-pc-windows-gnu
cp -R scripts/licenses/WebView2 "$dest/Licenses/"
python windows/runtime.py "$dest" "$(cygpath -m "$MINGW_PREFIX")"
zip="$PWD/$out/YaoPlay-v$version-windows-x64.zip"
rm -f "$zip"
(cd "$dest" && zip -qr "$zip" .)
echo "$zip"
