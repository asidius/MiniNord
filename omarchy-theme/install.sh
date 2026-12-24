#!/bin/sh
# Installs the MiniNord theme for Omarchy and switches to it.
# Run from a clone, or pipe it from GitHub: only the theme is installed.
set -e
dest="$HOME/.config/omarchy/themes/mininord"
case "$0" in
  *install.sh) src=$(cd "$(dirname "$0")" && pwd) ;;
  *)
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL -o "$tmp/repo.tar.gz" https://codeload.github.com/asidius/MiniNord/tar.gz/refs/heads/main
    tar -xzf "$tmp/repo.tar.gz" -C "$tmp"
    src="$tmp/MiniNord-main/omarchy-theme"
    ;;
esac
[ -f "$src/colors.toml" ] || { echo "Theme files not found" >&2; exit 1; }
rm -rf "$dest/backgrounds"
mkdir -p "$dest"
cp -r "$src"/. "$dest"/
rm -rf "$dest/install.sh" "$dest/README.md" "$dest/full"
omarchy theme set mininord
