#!/bin/sh
# Theme plus the full concept: bar widgets, brackets, meters and fastfetch.
# Undo with uninstall.sh. Safe to run again.
set -e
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

sh "$full/../install.sh"

mkdir -p "$save" "$cfg/plugins" "$HOME/.config/fastfetch"
[ -f "$cfg/shell.json" ] || cp "${OMARCHY_PATH:-/usr/share/omarchy}/config/omarchy/shell.json" "$cfg/shell.json"
[ -f "$save/shell.json" ] || cp "$cfg/shell.json" "$save/shell.json"

cp -r "$full"/plugins/. "$cfg/plugins/"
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
[ ! -f "$ff/config.jsonc" ] || [ -f "$save/fastfetch.jsonc" ] || cp "$ff/config.jsonc" "$save/fastfetch.jsonc"
cp "$full/fastfetch/config.jsonc" "$ff/config.jsonc"
cp "$full/fastfetch/mascot.png" "$ff/mininord.png"

omarchy-restart-shell
echo "Done. Undo: curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh"
