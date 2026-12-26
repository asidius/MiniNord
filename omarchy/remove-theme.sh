#!/bin/sh
# Removes the MiniNord theme and bar that earlier versions installed. Mini's
# chat settings, your own wallpapers and the unthemed Helium launcher stay.
cfg="$HOME/.config/omarchy"
save="$cfg/mininord-backup"
user=${USER:-$(id -un)}
echo "Removing the old MiniNord theme..."

# Copies of built-ins are only ours if they carry our brackets.
for p in menu notifications osd clock; do
  [ ! -f "$cfg/plugins/$user.$p/Brackets.qml" ] || omarchy plugin remove "$user.$p" --yes
done
for p in desk mascot meters vpn workspaces; do
  rm -rf "$cfg/plugins/mininord.$p"
done
# A shell installed since (Shibumi) owns shell.json: don't put the old one back.
if [ -f "$save/shell.json" ] && ! grep -qs hancore.shibumi "$cfg/shell.json"; then
  [ ! -f "$cfg/shell.json" ] || cp "$cfg/shell.json" "$cfg/shell.json.before-mini-cleanup"
  cp "$save/shell.json" "$cfg/shell.json"
fi

ff="$HOME/.config/fastfetch"
if grep -qs mininord "$ff/config.jsonc"; then
  rm -f "$ff/config.jsonc"
  [ ! -f "$save/fastfetch.jsonc" ] || cp "$save/fastfetch.jsonc" "$ff/config.jsonc"
fi
rm -f "$ff/mininord.png" "$ff/mininord.ans" "$ff/mininord-greet.sh" "$HOME/.config/fish/conf.d/mininord-greet.fish"
for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
  [ ! -f "$rc" ] || sed -i '/mininord-greet.sh.*# mininord$/d' "$rc"
done

case "$(cat "$HOME/.local/state/omarchy/current/theme.name" 2>/dev/null)" in
  mininord | mininord-vinyl) omarchy theme set tokyo-night ;;
esac
rm -rf "$cfg/themes/mininord" "$cfg/themes/mininord-vinyl" "$save"
