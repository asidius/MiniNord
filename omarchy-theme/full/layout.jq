def clone($id): $id | sub("^omarchy\\."; $user + ".");
def has($id): [.bar.layout[][] | .id] | index($id);
.bar.layout |= with_entries(.value |= map(
  if .id == "omarchy.menu" or .id == clone("omarchy.menu") then .id = "mininord.mascot"
  elif .id == "omarchy.workspaces" then .id = "mininord.workspaces"
  elif .id == "omarchy.clock" or .id == clone("omarchy.clock") then .format = "ddd d MMM  HH:mm"
  else . end))
| reduce ("mininord.vpn", "mininord.meters") as $w (.;
    if has($w) then . else
      (.bar.layout.right | map(.id) | index("omarchy.power")) as $i
      | ($i // (.bar.layout.right | length)) as $at
      | .bar.layout.right |= (.[:$at] + [{id: $w}] + .[$at:])
    end)
| .bar.background = "opaque"
| .plugins = (((.plugins // []) + [{id: "mininord.desk"}, {id: "mininord.chat"}, {id: clone("omarchy.menu")}]) | unique_by(.id))
