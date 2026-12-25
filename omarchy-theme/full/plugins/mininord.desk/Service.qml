import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland

// Corner brackets round the focused window.
Item {
  id: root

  property var win: null

  Process {
    id: active
    command: ["hyprctl", "-j", "activewindow"]
    stdout: StdioCollector {
      onStreamFinished: {
        var w = null
        try { w = JSON.parse(text) } catch (e) {}
        root.win = w && w.at && !w.fullscreen ? w : null
      }
    }
  }
  // Mouse resizes send no event, so poll as well as listen.
  Timer { interval: 300; running: true; repeat: true; onTriggered: active.running = true }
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
        visible: root.win !== null && monitor !== null && root.win.monitor === monitor.id
        x: visible ? root.win.at[0] - layer.screen.x - 3 : 0
        y: visible ? root.win.at[1] - layer.screen.y - 3 : 0
        width: visible ? root.win.size[0] + 6 : 0
        height: visible ? root.win.size[1] + 6 : 0
      }
    }
  }
}
