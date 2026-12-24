#!/bin/sh
# Installs the MiniNord theme for Omarchy and switches to it.
set -e
src=$(cd "$(dirname "$0")" && pwd)
dest="$HOME/.config/omarchy/themes/mininord"
mkdir -p "$dest"
cp -r "$src"/. "$dest"/
rm "$dest/install.sh" "$dest/README.md"
omarchy theme set mininord
