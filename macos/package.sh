#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked

app=target/release/YaoPlay.app
icons=target/release/YaoPlay.iconset
mkdir -p "$app/Contents/"{MacOS,Resources} "$icons"
install -m 755 target/release/yaoplay "$app/Contents/MacOS/yaoplay"
version=$(cargo pkgid | sed 's/^.*[#@]//')
sed "s/@VERSION@/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
cp -R macos/*.lproj "$app/Contents/Resources/"
plutil -lint "$app/Contents/Info.plist" "$app/Contents/Resources/"*.lproj/InfoPlist.strings
swift macos/icon.swift "$icons"
iconutil -c icns "$icons" -o "$app/Contents/Resources/YaoPlay.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
echo "$app"
