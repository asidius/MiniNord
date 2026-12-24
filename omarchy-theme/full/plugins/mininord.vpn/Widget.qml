import QtQuick
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Reads only the tunnel interface and MiniNord's status file.
BarWidget {
  id: root
  moduleName: "mininord.vpn"

  property bool up: false
  property string country: ""

  implicitWidth: vertical ? barSize : row.implicitWidth + 16
  implicitHeight: barSize

  Process {
    id: probe
    command: ["sh", "-c", "[ -e /sys/class/net/mininord ] && { echo up; head -n1 /run/mininord.status 2>/dev/null; }; true"]
    stdout: StdioCollector {
      onStreamFinished: {
        var lines = text.split("\n")
        root.up = lines[0] === "up"
        var code = /^[a-z]{2}/.exec(lines[1] || "")
        root.country = code ? code[0].toUpperCase() : ""
      }
    }
  }
  Timer { interval: 3000; running: true; repeat: true; triggeredOnStart: true; onTriggered: probe.running = true }

  Row {
    id: row
    anchors.centerIn: parent
    spacing: 6
    Text {
      anchors.verticalCenter: parent.verticalCenter
      text: root.vertical ? "" : root.up ? ("VPN " + root.country).trim() : "VPN OFF"
      color: root.up ? Commons.Color.accent : Qt.darker(Commons.Color.bar.text, 1.8)
      font.family: Style.font.family
      font.pixelSize: Style.font.body
      font.bold: true
    }
    Rectangle {
      anchors.verticalCenter: parent.verticalCenter
      width: 10
      height: 10
      color: root.up ? Commons.Color.accent : "transparent"
      border.width: root.up ? 0 : 2
      border.color: Qt.darker(Commons.Color.bar.text, 1.8)
    }
  }
  MouseArea {
    anchors.fill: parent
    cursorShape: Qt.PointingHandCursor
    onClicked: if (root.bar) root.bar.run("mininord")
  }
}
