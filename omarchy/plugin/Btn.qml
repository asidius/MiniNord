import QtQuick

Rectangle {
  id: btn
  property string label: ""
  property bool on: false
  signal clicked()
  Theme { id: t }
  implicitWidth: name.implicitWidth + 24
  implicitHeight: 30
  color: on || area.containsMouse ? t.tint : t.raised
  border.color: on ? t.blue : t.line
  radius: t.radius
  Text { id: name; anchors.centerIn: parent; text: btn.label; color: btn.on ? t.blue : t.text; font.family: t.font; font.pixelSize: 12 }
  MouseArea { id: area; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: btn.clicked() }
}
