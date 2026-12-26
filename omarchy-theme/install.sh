#!/bin/sh
# Installs the MiniNord theme for Omarchy and switches to it.
# Run from a clone, or pipe it from GitHub: only the theme is installed.
set -e
name=mininord
[ "${1-}" != "--vinyl" ] || name=mininord-vinyl
dest="$HOME/.config/omarchy/themes/$name"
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
# The Vinyl style is the same theme with its own colours and wallpapers on top.
[ "$name" = mininord ] || { rm -rf "$dest/backgrounds"; cp -r "$src"/vinyl/. "$dest"/; }
rm -rf "$dest/install.sh" "$dest/README.md" "$dest/full" "$dest/vinyl" "$dest/chat.png"
omarchy theme set "$name"

# Omarchy colours Chromium through a system policy that Helium reads too, which
# recolours it and marks it "managed by your organisation". Start Helium with
# that policy folder hidden. Chromium keeps the theme.
apps="$HOME/.local/share/applications"
found=
for sys in /usr/share/applications/helium*.desktop /usr/local/share/applications/helium*.desktop; do
  [ -f "$sys" ] || continue
  command -v bwrap >/dev/null || { echo "Install bubblewrap to keep Helium unthemed" >&2; break; }
  name=$(basename "$sys" .desktop)
  local="$apps/$name.desktop"
  src="$sys"
  if [ -f "$local" ]; then
    # Keep a launcher you had already customised, and build from it.
    grep -q '^# mininord-unthemed' "$local" || cp "$local" "$local.orig"
    [ ! -f "$local.orig" ] || src="$local.orig"
  fi
  exe=$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "$src" | head -n 1)
  real=$(command -v "$exe") || continue
  wrap="$HOME/.local/bin/$name-unthemed"
  mkdir -p "$apps" "$HOME/.local/bin"
  cat >"$wrap" <<END
#!/bin/sh
# Helium without the Chromium system policies.
[ -d /etc/chromium/policies ] || exec "$real" "\$@"
exec bwrap --dev-bind / / --tmpfs /etc/chromium/policies -- "$real" "\$@"
END
  chmod +x "$wrap"
  {
    echo "# mininord-unthemed"
    awk -v exe="$exe" -v wrap="$wrap" 'index($0, "Exec=" exe) == 1 { $0 = "Exec=" wrap substr($0, length("Exec=" exe) + 1) } !/^# mininord-unthemed/' "$src"
  } >"$local"
  found=1
done
[ -z "$found" ] || echo "Helium left unthemed. Quit it fully and open it again."
