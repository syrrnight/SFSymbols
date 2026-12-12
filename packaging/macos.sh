#!/usr/bin/env bash
# Build a DMG for one architecture. Usage: macos.sh <version> <rust-target> <label>
set -euo pipefail
cd "$(dirname "$0")/.."
version=$1; target=$2; label=$3
work=$(mktemp -d)
app="$work/dmg/SFSymbols.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$work/icon.iconset" dist
cp "target/$target/release/sfsymbols" "$app/Contents/MacOS/sfsymbols"
for size in 16 32 128 256 512; do
  sips -z $size $size crates/night-catalog/assets/app-icon.png --out "$work/icon.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $((size*2)) $((size*2)) crates/night-catalog/assets/app-icon.png --out "$work/icon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/icon.iconset" -o "$app/Contents/Resources/app.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>SFSymbols</string>
<key>CFBundleDisplayName</key><string>SFSymbols</string>
<key>CFBundleIdentifier</key><string>me.syrrnight.sfsymbols</string>
<key>CFBundleExecutable</key><string>sfsymbols</string>
<key>CFBundleIconFile</key><string>app</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>2</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
# Ad-hoc signature: required to run on Apple Silicon. Not a Developer ID signature.
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$work/dmg/Applications"
hdiutil create -volname SFSymbols -srcfolder "$work/dmg" -ov -format UDZO "dist/SFSymbols-$version-macOS-$label.dmg"
