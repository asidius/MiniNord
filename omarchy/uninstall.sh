#!/bin/sh
# Takes Mini's chat and sprite off Omarchy.
cfg="$HOME/.config/omarchy"
# Give Shibumi its own file back first.
pin="$cfg/plugins/mininord.chat/shibumi-pin.sh"
[ ! -f "$pin" ] || sh "$pin" off --no-restart || true
rm -rf "$cfg/plugins/mininord.chat" "$cfg/plugins/mininord.bar"
rm -f "$cfg/mininord-chat.json" "$HOME/.local/share/applications/mininord-chat.desktop"
[ ! -f "$HOME/.config/hypr/bindings.lua" ] || sed -i '/omarchy-shell mininord chat.*-- mininord/d' "$HOME/.config/hypr/bindings.lua"
if [ -f "$cfg/shell.json" ]; then
  jq '(if .plugins then .plugins |= map(select(.id != "mininord.chat")) else . end)
    | if .bar.layout then .bar.layout |= map_values(map(select((.id? // .) != "mininord.bar"))) else . end' \
    "$cfg/shell.json" >"$cfg/shell.json.new" &&
    mv "$cfg/shell.json.new" "$cfg/shell.json"
fi
omarchy-restart-shell
