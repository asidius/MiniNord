#!/bin/sh
# Adds Mini to Omarchy 4: chat, agent and desktop sprite. Your theme and bar
# stay as they are. Safe to run again. Undo with uninstall.sh.
# --vinyl or --gruvbox picks a style, --nord goes back. With none, she matches
# the app's setting.
set -e
case "${1-}" in
  "") style=$(cat "$HOME/MiniNord/style" 2>/dev/null || true) asked= ;;
  --vinyl | --gruvbox | --nord) style=${1#--} asked=1 ;;
  *) echo "Unknown option: $1 (--vinyl, --gruvbox or --nord)" >&2; exit 1 ;;
esac
case "$style" in vinyl | gruvbox) ;; *) style= ;; esac
cfg="$HOME/.config/omarchy"
command -v omarchy >/dev/null || { echo "Omarchy 4 is required" >&2; exit 1; }

case "$0" in
  *install.sh) src=$(cd "$(dirname "$0")" && pwd) ;;
  *)
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL -o "$tmp/repo.tar.gz" https://codeload.github.com/asidius/MiniNord/tar.gz/refs/heads/main
    tar -xzf "$tmp/repo.tar.gz" -C "$tmp"
    src="$tmp/MiniNord-main/omarchy"
    ;;
esac

# The old MiniNord theme and bar are gone; take them off if they're still here.
for old in "$cfg/mininord-backup" "$cfg/themes/mininord" "$cfg/themes/mininord-vinyl" "$cfg/plugins/mininord.desk"; do
  [ ! -d "$old" ] || { sh "$src/remove-theme.sh"; break; }
done

mkdir -p "$cfg/plugins"
rm -rf "$cfg/plugins/mininord.chat" "$cfg/plugins/mininord.bar"
cp -r "$src/plugin" "$cfg/plugins/mininord.chat"
cp -r "$src/bar" "$cfg/plugins/mininord.bar"
[ -z "$style" ] || cp -r "$src/$style/." "$cfg/plugins/mininord.chat/"
[ -z "$style" ] || cp "$src/$style/icon.png" "$cfg/plugins/mininord.bar/"
[ -f "$cfg/shell.json" ] || cp "${OMARCHY_PATH:-/usr/share/omarchy}/config/omarchy/shell.json" "$cfg/shell.json"
# Her face goes in the bar's left (or top) section, unless you've moved it.
jq '.plugins = (((.plugins // []) + [{id: "mininord.chat"}]) | unique_by(.id))
  | if [.bar.layout // {} | .[] | .[] | .id? // .] | index("mininord.bar") then .
    else .bar.layout.left += [{id: "mininord.bar"}] end' "$cfg/shell.json" >"$cfg/shell.json.new"
mv "$cfg/shell.json.new" "$cfg/shell.json"
# If she's on Shibumi's side bar, bring those lines up to date too.
pin="$cfg/plugins/mininord.chat/shibumi-pin.sh"
[ "$(sh "$pin" status)" != on ] || sh "$pin" on --no-restart || true
omarchy-shell shell rescanPlugins >/dev/null 2>&1 || true

# The VPN app follows: it reads this file while it runs.
if [ -n "$asked" ]; then
  mkdir -p "$HOME/MiniNord"
  if [ -n "$style" ]; then echo "$style" >"$HOME/MiniNord/style"; else rm -f "$HOME/MiniNord/style"; fi
fi

# A launcher entry for Mini's settings, and Super+Alt+M to talk to her.
apps="$HOME/.local/share/applications"
mkdir -p "$apps"
cat >"$apps/mininord-chat.desktop" <<END
[Desktop Entry]
Type=Application
Name=Mini Settings
Comment=Choose how Mini looks and what she does
Exec=omarchy-shell mininord settings
Icon=$cfg/plugins/mininord.chat/art/happy.png
END
bindings="$HOME/.config/hypr/bindings.lua"
if [ -f "$bindings" ] && ! grep -q "omarchy-shell mininord chat" "$bindings"; then
  printf '\no.bind("SUPER + ALT + M", "Talk to Mini", "omarchy-shell mininord chat") -- mininord\n' >>"$bindings"
  hyprctl reload >/dev/null 2>&1 || true
fi

omarchy-restart-shell
echo "Click Mini in the bar, or press Super+Alt+M. Right-click her for settings."
echo "Undo: curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy/uninstall.sh | sh"
