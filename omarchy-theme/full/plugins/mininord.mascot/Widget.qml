import QtQuick
import qs.Ui

BarWidget {
  id: root
  moduleName: "mininord.mascot"
  implicitWidth: barSize + 6
  implicitHeight: barSize

  Image {
    anchors.centerIn: parent
    width: root.barSize - 4
    height: width
    source: Qt.resolvedUrl("head.png")
    smooth: true
    mipmap: true
  }
  MouseArea {
    anchors.fill: parent
    cursorShape: Qt.PointingHandCursor
    acceptedButtons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => { if (root.bar) root.bar.run(mouse.button === Qt.RightButton ? "omarchy-shell mininord chat" : "omarchy-menu") }
  }
}
