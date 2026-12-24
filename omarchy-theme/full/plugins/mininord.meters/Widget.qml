import QtQuick
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "mininord.meters"

  property int cpu: 0
  property int mem: 0
  property int bat: -1
  property var last: null

  visible: !vertical
  implicitWidth: vertical ? 0 : row.implicitWidth + 16
  implicitHeight: barSize

  function update(text) {
    var f = text.trim().split("\n")
    if (f.length < 2) return
    var t = f[0].trim().split(/\s+/).slice(1, 9).map(Number)
    var total = t.reduce(function(a, b) { return a + b }, 0)
    var idle = t[3] + t[4]
    if (last && total > last.total)
      cpu = Math.round(100 * (1 - (idle - last.idle) / (total - last.total)))
    last = { total: total, idle: idle }
    mem = Number(f[1])
    bat = f.length > 2 ? Number(f[2]) : -1
  }

  Process {
    id: probe
    command: ["sh", "-c", "head -n1 /proc/stat; awk '/^MemTotal/{t=$2} /^MemAvailable/{a=$2} END{printf \"%d\\n\", (t-a)*100/t}' /proc/meminfo; cat /sys/class/power_supply/BAT*/capacity 2>/dev/null | head -n1"]
    stdout: StdioCollector { onStreamFinished: root.update(text) }
  }
  Timer { interval: 3000; running: true; repeat: true; triggeredOnStart: true; onTriggered: probe.running = true }

  Row {
    id: row
    anchors.centerIn: parent
    spacing: 14
    Repeater {
      model: root.bat < 0 ? ["CPU", "MEM"] : ["CPU", "MEM", "BAT"]
      Row {
        id: meter
        required property string modelData
        readonly property int value: modelData === "CPU" ? root.cpu : modelData === "MEM" ? root.mem : root.bat
        spacing: 6
        Text {
          anchors.verticalCenter: parent.verticalCenter
          text: meter.modelData
          color: Qt.darker(Commons.Color.bar.text, 1.7)
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
        }
        Row {
          anchors.verticalCenter: parent.verticalCenter
          spacing: 2
          Repeater {
            model: 10
            Rectangle {
              required property int index
              width: 4
              height: 11
              color: index < Math.round(meter.value / 10) ? Commons.Color.accent : Qt.alpha(Commons.Color.bar.text, 0.14)
            }
          }
        }
      }
    }
  }
}
