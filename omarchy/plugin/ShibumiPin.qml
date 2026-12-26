import QtQuick
import Quickshell

// Mini's pill on Shibumi's V3 side bar. shibumi-pin.sh adds the lines that load it.
Item {
  id: root
  property var palette: null
  property bool onRight: false

  Rectangle {
    width: 30; height: 30
    anchors { horizontalCenter: parent.horizontalCenter; top: parent.top }
    radius: 15
    color: root.palette?.shellFill ?? "#161819"
    border.width: Math.max(1, root.palette?.pillBorderWidth ?? 1)
    border.color: area.containsMouse ? root.palette?.ink ?? "white" : root.palette?.islandBorder ?? "#444444"
    Image {
      anchors.centerIn: parent
      width: 22; height: 22
      source: "file://" + Quickshell.env("HOME") + "/.config/omarchy/plugins/mininord.bar/icon.png"
      smooth: true; mipmap: true
    }
    MouseArea {
      id: area
      anchors.fill: parent
      acceptedButtons: Qt.LeftButton | Qt.RightButton
      hoverEnabled: true
      cursorShape: Qt.PointingHandCursor
      onClicked: function(mouse) {
        Quickshell.execDetached(["omarchy-shell", "mininord"].concat(
          mouse.button === Qt.RightButton ? ["settings"] : ["pin", root.onRight ? "right" : "left"]))
      }
    }
  }
}
