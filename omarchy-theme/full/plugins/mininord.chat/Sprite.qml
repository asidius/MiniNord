import QtQuick

Item {
  id: root
  property var brain
  property string bubble: ""
  property string face: "happy"
  readonly property int art: brain.cfg.size === "small" ? 180 : brain.cfg.size === "large" ? 340 : 260
  readonly property alias body: figure
  signal clicked()
  function speak(text, mood) {
    bubble = text
    face = mood
    hide.restart()
  }
  width: Math.max(art, 280)
  height: art + 110
  Theme { id: c }
  Timer { id: hide; interval: 9000; onTriggered: { root.bubble = ""; root.face = "happy" } }

  Card {
    visible: root.bubble !== ""
    anchors { bottom: figure.top; bottomMargin: 8; horizontalCenter: parent.horizontalCenter }
    width: Math.min(words.implicitWidth + 28, root.width - 8)
    height: words.height + 20
    Text {
      id: words
      x: 14; y: 10
      width: Math.min(implicitWidth, root.width - 36)
      text: root.bubble
      textFormat: Text.PlainText
      wrapMode: Text.Wrap
      maximumLineCount: 4
      elide: Text.ElideRight
      color: c.text
      font.family: c.font; font.pixelSize: 13
    }
  }
  Image {
    id: figure
    anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
    width: root.art; height: root.art
    source: Qt.resolvedUrl("art/" + root.face + ".png")
    smooth: true; mipmap: true
    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.clicked() }
  }
}
