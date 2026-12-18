#!/bin/sh
# Packages a built binary for Linux: linux/package.sh [binary] [output folder]
# Makes nimbo-linux-x64.tar.gz, and Nimbo-x86_64.AppImage too when appimagetool is on the PATH.
set -eu
cd "$(dirname "$0")/.."
binary="${1:-target/release/nimbo}"
out="${2:-target}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

folder="$work/nimbo"
mkdir -p "$folder/licenses"
cp "$binary" "$folder/nimbo"
cp linux/nimbo.desktop linux/nimbo.png linux/install.sh README.md LICENSE "$folder/"
cp assets/fonts/OFL-*.txt "$folder/licenses/"
chmod 755 "$folder/nimbo" "$folder/install.sh"
tar -czf "$out/nimbo-linux-x64.tar.gz" -C "$work" nimbo
echo "$out/nimbo-linux-x64.tar.gz"

if command -v appimagetool > /dev/null; then
    app="$work/Nimbo.AppDir"
    install -Dm755 "$binary" "$app/usr/bin/nimbo"
    install -Dm644 linux/nimbo.desktop "$app/usr/share/applications/nimbo.desktop"
    install -Dm644 linux/nimbo.png "$app/usr/share/icons/hicolor/256x256/apps/nimbo.png"
    cp linux/nimbo.desktop linux/nimbo.png "$app/"
    ln -s usr/bin/nimbo "$app/AppRun"
    ARCH=x86_64 appimagetool --no-appstream "$app" "$out/Nimbo-x86_64.AppImage" > /dev/null
    echo "$out/Nimbo-x86_64.AppImage"
fi
