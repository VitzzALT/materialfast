#!/bin/sh
# Installs Nimbo for the current user: ./install.sh, or ./install.sh --uninstall to remove it.
set -eu
cd "$(dirname "$0")"
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
desktop="$data/applications/nimbo.desktop"
icon="$data/icons/hicolor/256x256/apps/nimbo.png"
legacy_desktop="$data/applications/tubefast.desktop"
legacy_icon="$data/icons/hicolor/256x256/apps/tubefast.png"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$bin/nimbo" "$desktop" "$icon" "$bin/tubefast" "$legacy_desktop" "$legacy_icon"
    echo "Nimbo is removed. Your library and sign-in stay until you delete $data/nimbo."
    exit
fi

rm -f "$bin/tubefast" "$legacy_desktop" "$legacy_icon"
install -Dm755 nimbo "$bin/nimbo"
install -Dm644 nimbo.png "$icon"
mkdir -p "$(dirname "$desktop")"
sed "s|^Exec=.*|Exec=$bin/nimbo|" nimbo.desktop > "$desktop"
command -v update-desktop-database > /dev/null && update-desktop-database -q "$data/applications" || true
echo "Nimbo is installed. Open it from your app menu, or run $bin/nimbo."
