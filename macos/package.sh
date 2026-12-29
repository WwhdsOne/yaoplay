#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=. -C link-arg=-Wl,-headerpad_max_install_names"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$PWD=."
cargo build --release --locked

out=target/release
stage=$(mktemp -d "$out/yaoplay.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/YaoPlay.app"
icons="$stage/YaoPlay.iconset"
mkdir -p "$app/Contents/"{MacOS,Resources} "$icons"
install -m 755 "$out/yaoplay" "$app/Contents/MacOS/yaoplay"
version=$(cargo pkgid | sed 's/^.*[#@]//')
archive="YaoPlay-v$version-macos-arm64.zip"
sed "s/@VERSION@/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
cp -R macos/*.lproj "$app/Contents/Resources/"
swift macos/icon.swift "$icons"
iconutil -c icns "$icons" -o "$app/Contents/Resources/YaoPlay.icns"
cp LICENSE "$app/Contents/Resources/"
python3 scripts/notices.py "$app/Contents/Resources/Licenses" aarch64-apple-darwin
python3 macos/bundle.py "$app"
plutil -lint "$app/Contents/Info.plist" "$app/Contents/Resources/"*.lproj/InfoPlist.strings
for lib in "$app/Contents/Frameworks/"*.dylib; do
    codesign --force --sign - "$lib"
done
codesign --force --sign - "$app"
ditto -c -k --norsrc --noextattr --keepParent "$app" "$stage/$archive"
ditto -x -k "$stage/$archive" "$stage/unpacked"
unpacked="$stage/unpacked/YaoPlay.app"
codesign --verify --deep --strict "$unpacked"
env -i PATH=/usr/bin:/bin /usr/bin/python3 macos/bundle.py "$unpacked" --verify
rm -rf "$out/YaoPlay.app"
mv "$unpacked" "$out/"
mv "$stage/$archive" "$out/"
echo "$out/YaoPlay.app"
shasum -a 256 "$out/$archive"
