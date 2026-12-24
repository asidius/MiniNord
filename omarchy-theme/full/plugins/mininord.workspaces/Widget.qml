import QtQuick
import Quickshell
import Quickshell.Hyprland
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Filled square: shown. Outline: has windows. Dot: empty.
BarWidget {
  id: root
  moduleName: "mininord.workspaces"

  readonly property var monitor: {
    var window = root.QsWindow.window
    var screen = window ? window.screen : null
    return screen ? Hyprland.monitorFor(screen) : Hyprland.focusedMonitor
  }
  readonly property int activeId: monitor && monitor.activeWorkspace ? monitor.activeWorkspace.id : 1
  // Omarchy numbers each monitor's workspaces in blocks of ten.
  readonly property int block: Math.floor((Math.max(1, activeId) - 1) / 10)

  function workspaceById(id) {
    var values = Hyprland.workspaces.values
    for (var i = 0; i < values.length; i++)
      if (values[i].id === id) return values[i]
    return null
  }

  readonly property var ids: {
    var base = block * 10
    var out = [base + 1, base + 2, base + 3, base + 4, base + 5]
    var values = Hyprland.workspaces.values
    for (var i = 0; i < values.length; i++) {
      var id = values[i].id
      if (id > base + 5 && id <= base + 10) out.push(id)
    }
    return out.sort(function(a, b) { return a - b })
  }

  implicitWidth: vertical ? barSize : row.implicitWidth + 8
  implicitHeight: vertical ? row.implicitHeight + 8 : barSize

  Grid {
    id: row
    anchors.centerIn: parent
    columns: root.vertical ? 1 : root.ids.length
    spacing: 4

    Repeater {
      model: root.ids
      Item {
        id: cell
        required property int modelData
        readonly property var ws: root.workspaceById(modelData)
        readonly property bool shown: root.activeId === modelData
        readonly property bool occupied: ws !== null && ws.toplevels.values.length > 0
        width: 16
        height: 16

        Rectangle {
          anchors.centerIn: parent
          width: cell.shown || cell.occupied ? 12 : 4
          height: width
          color: cell.shown ? Commons.Color.accent : cell.occupied ? "transparent" : Qt.darker(Commons.Color.bar.text, 1.8)
          border.width: cell.occupied && !cell.shown ? 2 : 0
          border.color: Commons.Color.accent
        }
        MouseArea {
          anchors.fill: parent
          cursorShape: Qt.PointingHandCursor
          onClicked: Hyprland.dispatch("o.workspaces.focus(" + ((cell.modelData - 1) % 10 + 1) + ", \""
            + (root.monitor ? root.monitor.name : "") + "\")")
        }
      }
    }
  }
}
