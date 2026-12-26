#!/bin/sh
# Restores the bar and fastfetch as they were. The theme stays.
cfg="$HOME/.config/omarchy"
save="$cfg/mininord-backup"
user=${USER:-$(id -un)}
for p in menu notifications osd clock; do
  [ -d "$cfg/plugins/$user.$p" ] && omarchy plugin remove "$user.$p"
done
rm -rf "$cfg"/plugins/mininord.*
rm -f "$cfg/mininord-chat.json" "$HOME/.local/share/applications/mininord-chat.desktop"
[ ! -f "$HOME/.config/hypr/bindings.lua" ] || sed -i '/omarchy-shell mininord chat.*-- mininord/d' "$HOME/.config/hypr/bindings.lua"
[ -f "$save/shell.json" ] && cp "$save/shell.json" "$cfg/shell.json"
ff="$HOME/.config/fastfetch"
rm -f "$ff/config.jsonc" "$ff/mininord.png" "$ff/mininord.ans" "$ff/mininord-greet.sh" "$HOME/.config/fish/conf.d/mininord-greet.fish"
for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
  [ ! -f "$rc" ] || sed -i '/mininord-greet.sh.*# mininord$/d' "$rc"
done
[ -f "$save/fastfetch.jsonc" ] && cp "$save/fastfetch.jsonc" "$ff/config.jsonc"
rm -rf "$save"
rm -f "$HOME/MiniNord/style"
omarchy-restart-shell
