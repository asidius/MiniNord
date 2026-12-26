#!/bin/sh
# Puts Mini on Shibumi's V3 side bar. Shibumi draws only its own widgets there,
# so "on" edits one Shibumi file and "off" puts it back exactly. Turn it off
# before updating Shibumi: it won't update a file that was changed.
#   shibumi-pin.sh on|off|status [--no-restart]
set -e
file="$HOME/.config/omarchy/plugins/hancore.shibumi.bar/styles/light/BarSurface.qml"
case "${1-}" in on | off | status) ;; *) echo "Usage: shibumi-pin.sh on|off|status" >&2; exit 1 ;; esac
if [ "$1" = status ]; then
  if [ ! -f "$file" ]; then echo none; elif grep -q mininord-pin "$file"; then echo on; else echo off; fi
  exit
fi
[ -f "$file" ] || { echo "Shibumi isn't installed." >&2; exit 1; }

changed=$(python3 -I - "$file" "$1" <<'PY'
import os, shutil, sys

path, want = sys.argv[1], sys.argv[2]
before = text = open(path, encoding="utf-8").read()

MODEL = "        root.bar.unassignedLayoutEntries('right'), root.bar.nativeTrayEntries)"
ROOM = "        const above = top.extent + air + before.extent + clock.pivot"
TOOLS = "      && !marks.opened && !surface.item?.panel && !surface.item?.popup && !marks.plugins.some(p => p.opened))"
# Shibumi's split/join link must not pop up over her pill.
CLEAR = "      && !(miniPin.height > 0 && observer.point.position.y >= miniPin.y - 3\n        && observer.point.position.y < miniPin.y + 33)) // mininord-pin"
LANE = """    Lane {
      id: before
      entries: root.blocks.center.slice(0, root.pivotIndex)
      fromEnd: true
      y: clock.y - height
      height: Math.min(block.height, Math.max(clock.y / 2, clock.y - top.extent - lanes.air))
    }
"""
PIN = """    // mininord-pin: Mini, just above the clock
    Loader {
      id: miniPin
      source: 'file://' + Quickshell.env('HOME') + '/.config/omarchy/plugins/mininord.chat/ShibumiPin.qml'
      width: parent.width
      height: status === Loader.Ready ? 30 + lanes.air : 0
      y: clock.y - height
      onHeightChanged: Qt.callLater(marks.settle)
      onLoaded: {
        item.palette = Qt.binding(() => root.paletteTokens)
        item.onRight = Qt.binding(() => root.bar.position === 'right')
      }
    }
"""
edits = [
    (MODEL + "\n", MODEL + ".filter(e => (e.id ?? e) !== 'mininord.bar') // mininord-pin\n"),
    (ROOM + "\n", ROOM + " + miniPin.height // mininord-pin\n"),
    (TOOLS + "\n", TOOLS[:-1] + "\n" + CLEAR + "\n"),
    (LANE, PIN + LANE
        .replace("y: clock.y - height", "y: clock.y - miniPin.height - height")
        .replace("clock.y - top.extent", "clock.y - miniPin.height - top.extent")),
]
# Take out what's there (an older version's lines too), then put the current ones in.
for old, new in edits:
    if text.count(new) == 1:
        text = text.replace(new, old)
if "mininord-pin" in text:
    sys.exit("The Mini lines in this file were edited. Run: shibumi-suite repair")
if want == "on":
    for old, new in edits:
        if text.count(old) != 1:
            sys.exit("This Shibumi version isn't supported. Nothing was changed.")
        text = text.replace(old, new)
if text == before:
    sys.exit()
tmp = path + ".mininord"
with open(tmp, "w", encoding="utf-8") as out:
    out.write(text)
shutil.copymode(path, tmp)
os.replace(tmp, path)
print("changed")
PY
)
if [ "$changed" = changed ] && [ "${2-}" != --no-restart ]; then
  setsid -f omarchy-restart-shell >/dev/null 2>&1
fi
