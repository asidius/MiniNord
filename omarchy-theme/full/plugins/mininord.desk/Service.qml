import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland

// Corner brackets round the focused window, and a notification when the VPN changes.
Item {
  id: root

  property var win: null
  property var server: null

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

  Process {
    id: vpn
    command: ["sh", "-c", "[ -e /sys/class/net/mininord ] && sed -n 2p /run/mininord.status 2>/dev/null; true"]
    stdout: StdioCollector {
      onStreamFinished: {
        var name = text.trim()
        if (root.server !== null && name !== root.server)
          Quickshell.execDetached(["notify-send", "MiniNord", name ? "Connected\n" + name : "Disconnected"])
        root.server = name
      }
    }
  }
  Timer { interval: 3000; running: true; repeat: true; triggeredOnStart: true; onTriggered: vpn.running = true }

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
