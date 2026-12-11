#!/usr/bin/env bash
# Build the x86_64 AppImage from target/release. Usage: linux.sh <version>
set -euo pipefail
cd "$(dirname "$0")/.."
version=$1
app=$(mktemp -d)/SFSymbols.AppDir
install -Dm755 target/release/sfsymbols "$app/usr/bin/sfsymbols"
install -Dm644 crates/night-catalog/assets/app-icon.png "$app/sficons-by-night.png"
install -Dm644 crates/night-catalog/assets/app-icon.svg "$app/usr/share/icons/hicolor/scalable/apps/sficons-by-night.svg"
cat > "$app/sficons-by-night.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=SFSymbols
Comment=Browse and preview symbols offline
Exec=sfsymbols
Icon=sficons-by-night
Categories=Graphics;Development;
StartupWMClass=sficons-by-night
Terminal=false
X-AppImage-Version=$version
DESKTOP
ln -s usr/bin/sfsymbols "$app/AppRun"
tool=$(mktemp -d)/appimagetool
curl -fsSL -o "$tool" https://github.com/AppImage/appimagetool/releases/download/1.9.0/appimagetool-x86_64.AppImage
chmod +x "$tool"
mkdir -p dist
ARCH=x86_64 "$tool" --appimage-extract-and-run "$app" "dist/SFSymbols-$version-Linux-x86_64.AppImage"
