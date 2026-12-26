#!/bin/sh
# Theme plus the full concept: bar widgets, brackets, meters and fastfetch.
# Undo with uninstall.sh. Safe to run again.
# With --vinyl, everything wears the Vinyl style: the other Mini and worn records.
set -e
vinyl=
case "${1-}" in
  "") ;;
  --vinyl) vinyl=1 ;;
  *) echo "Unknown option: $1 (only --vinyl)" >&2; exit 1 ;;
esac
cfg="$HOME/.config/omarchy"
save="$cfg/mininord-backup"
command -v omarchy >/dev/null || { echo "Omarchy 4 is required" >&2; exit 1; }

case "$0" in
  *install.sh) full=$(cd "$(dirname "$0")" && pwd) ;;
  *)
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    curl -fsSL -o "$tmp/repo.tar.gz" https://codeload.github.com/asidius/MiniNord/tar.gz/refs/heads/main
    tar -xzf "$tmp/repo.tar.gz" -C "$tmp"
    full="$tmp/MiniNord-main/omarchy-theme/full"
    ;;
esac

sh "$full/../install.sh" ${vinyl:+--vinyl}

mkdir -p "$save" "$cfg/plugins" "$HOME/.config/fastfetch"
[ -f "$cfg/shell.json" ] || cp "${OMARCHY_PATH:-/usr/share/omarchy}/config/omarchy/shell.json" "$cfg/shell.json"
[ -f "$save/shell.json" ] || cp "$cfg/shell.json" "$save/shell.json"

rm -rf "$cfg/plugins/mininord.chat/Sprite.qml" "$cfg/plugins/mininord.desk/mini-on.png" "$cfg/plugins/mininord.desk/mini-off.png"
cp -r "$full"/plugins/. "$cfg/plugins/"
[ -z "$vinyl" ] || cp -r "$full"/vinyl/plugins/. "$cfg/plugins/"
omarchy-shell shell rescanPlugins >/dev/null || true

# Editable copies of built-ins, so Omarchy's own files are never touched.
user=${USER:-$(id -un)}
patch() { # name file sed-expression marker
  dir="$cfg/plugins/$user.$1"
  [ -d "$dir" ] || omarchy plugin clone "omarchy.$1" || { echo "Skipped $1: could not clone" >&2; return 0; }
  cp "$full/patch/Brackets.qml" "$dir/"
  grep -q "$4" "$dir/$2" || sed -i "$3" "$dir/$2"
  grep -q "$4" "$dir/$2" || echo "Skipped $1: Omarchy's code has changed" >&2
}
brackets='a\      Brackets { anchors.fill: parent }'
patch menu Menu.qml "/^ *id: card\$/$brackets" "Brackets {"
patch notifications Toast.qml "/^ *id: plate\$/$brackets" "Brackets {"
patch osd Osd.qml "/^ *id: card\$/$brackets" "Brackets {"
# Volume and brightness as segments.
patch osd Osd.qml 's|height: Math.max(Style.space(6), Style.spacing.sm)|height: Style.space(16)\n          Repeater { model: 19; delegate: Rectangle { required property int index; z: 2; x: (index + 1) * parent.width / 20 - 1; width: 3; height: parent.height; color: Commons.Color.background } }|' "model: 19"
patch clock BarWidget.qml 's|displayText: formatted(displayDate)$|displayText: formatted(displayDate).toUpperCase()|' "toUpperCase"

# Keep the existing bar layout; swap in and add only what the concept needs.
jq --arg user "$user" -f "$full/layout.jq" "$cfg/shell.json" >"$cfg/shell.json.new"
mv "$cfg/shell.json.new" "$cfg/shell.json"

ff="$HOME/.config/fastfetch"
[ ! -f "$ff/config.jsonc" ] || [ -f "$save/fastfetch.jsonc" ] || grep -q mininord "$ff/config.jsonc" || cp "$ff/config.jsonc" "$save/fastfetch.jsonc"
cp "$full/fastfetch/config.jsonc" "$ff/config.jsonc"
cp "$full/fastfetch/mininord.png" "$full/fastfetch/greet.sh" "$ff/"
rm -f "$ff/mininord.ans"
mv "$ff/greet.sh" "$ff/mininord-greet.sh"
[ -z "$vinyl" ] || cp "$full/vinyl/fastfetch/config.jsonc" "$full/vinyl/fastfetch/mininord.png" "$ff/"

# The VPN app follows: it reads this file while it runs.
if [ -n "$vinyl" ]; then
  mkdir -p "$HOME/MiniNord"
  echo vinyl >"$HOME/MiniNord/style"
else
  rm -f "$HOME/MiniNord/style"
fi

# Show her when a terminal opens.
line='[ -f ~/.config/fastfetch/mininord-greet.sh ] && . ~/.config/fastfetch/mininord-greet.sh # mininord'
for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
  [ -f "$rc" ] || continue
  grep -q "# mininord$" "$rc" || printf '\n%s\n' "$line" >>"$rc"
done
if command -v fish >/dev/null; then
  mkdir -p "$HOME/.config/fish/conf.d"
  cp "$full/fastfetch/greet.fish" "$HOME/.config/fish/conf.d/mininord-greet.fish"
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
echo "Talk to Mini: Super+Alt+M or right-click her in the bar. Set up her model in Mini Settings."
echo "Done. Undo: curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh"
