import QtQuick
import qs.Ui

// Mini's face in the bar. The chat itself lives in the mininord.chat plugin.
BarWidget {
  id: root
  moduleName: "mininord.bar"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    iconComponent: Component {
      Image {
        width: 64; height: 64
        source: Qt.resolvedUrl("icon.png")
        fillMode: Image.PreserveAspectFit
        smooth: true; mipmap: true
      }
    }
    tooltipText: "Talk to Mini"
    onPressed: function(b) {
      if (root.bar) root.bar.run("omarchy-shell mininord " + (b === Qt.RightButton ? "settings" : "chat"))
    }
  }
}
