import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland

// Corner brackets round the focused window.
Item {
  id: root

  property var win: null
  // Height of Omarchy's title bar, or 0 without its plugin.
  property int barHeight: 0
  // These corners are a separate layer, told where the window is only after it
  // gets there. So they hide while it moves and return once it rests.
  property bool moving: false
  property string placed: ""
  function follow(w) {
    var now = w ? w.address + ":" + w.at + ":" + w.size : ""
    if (w && placed.startsWith(w.address + ":") && now !== placed) {
      moving = true
      rest.restart()
    }
    placed = now
  }
  Timer { id: rest; interval: 250; onTriggered: root.moving = false }

  // Omarchy puts a title bar above floating windows, which the window's own
  // position and size leave out. These classes draw their own header instead.
  readonly property var ownHeader: /^(((google-)?[cC]hrom(e|ium)|[bB]rave-(browser|origin)|[mM]icrosoft-edge|Vivaldi-stable|helium)|WebcamOverlay-(small|medium|large))$/
  function titlebar(w) {
    if (!w.floating || ownHeader.test(w.class)) return 0
    if ((w.tags || []).some(t => t.replace("*", "") === "pip")) return 0
    return barHeight
  }

  Process {
    id: active
    command: ["hyprctl", "-j", "activewindow"]
    stdout: StdioCollector {
      onStreamFinished: {
        var w = null
        try { w = JSON.parse(text) } catch (e) {}
        root.win = w && w.at && !w.fullscreen ? w : null
        root.follow(root.win)
        if (root.win && root.win.floating) bar.running = true
      }
    }
  }
  Process {
    id: bar
    command: ["hyprctl", "-j", "getoption", "plugin:hyprbars:bar_height"]
    stdout: StdioCollector {
      onStreamFinished: {
        var h = 0
        try { h = JSON.parse(text).int || 0 } catch (e) {}
        root.barHeight = h
      }
    }
  }
  // Mouse drags and resizes send no event, so poll as well as listen. Floating
  // windows are the ones that get dragged, so they're checked more often.
  Timer { interval: root.win && root.win.floating ? 80 : 300; running: true; repeat: true; onTriggered: active.running = true }
  Connections {
    target: Hyprland
    function onRawEvent(event) { active.running = true }
  }

  Variants {
    model: Quickshell.screens
    PanelWindow {
      id: layer
      required property var modelData
      screen: modelData
      anchors { top: true; bottom: true; left: true; right: true }
      color: "transparent"
      exclusionMode: ExclusionMode.Ignore
      WlrLayershell.layer: WlrLayer.Top
      WlrLayershell.namespace: "mininord-brackets"
      mask: Region {}

      Brackets {
        readonly property var monitor: Hyprland.monitorFor(layer.screen)
        visible: root.win !== null && !root.moving && monitor !== null && root.win.monitor === monitor.id
        readonly property int header: visible ? root.titlebar(root.win) : 0
        x: visible ? root.win.at[0] - layer.screen.x - 3 : 0
        y: visible ? root.win.at[1] - layer.screen.y - header - 3 : 0
        width: visible ? root.win.size[0] + 6 : 0
        height: visible ? root.win.size[1] + header + 6 : 0
      }
    }
  }
}
