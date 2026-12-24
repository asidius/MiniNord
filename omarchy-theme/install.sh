#!/bin/sh
# Installs the MiniNord theme for Omarchy and switches to it.
set -e
src=$(cd "$(dirname "$0")" && pwd)
dest="$HOME/.config/omarchy/themes/mininord"
rm -rf "$dest/backgrounds"
mkdir -p "$dest"
cp -r "$src"/. "$dest"/
rm "$dest/install.sh" "$dest/README.md"
omarchy theme set mininord
