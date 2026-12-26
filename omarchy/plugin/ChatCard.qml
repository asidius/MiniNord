import QtQuick

Card {
  id: root
  property var brain
  signal closed()
  signal settings()
  function focusInput() { input.forceActiveFocus() }
  width: 380
  height: 520
  Theme { id: c }

  Text { x: 16; y: 14; text: "MINI"; color: c.blue; font.family: c.font; font.pixelSize: 15; font.bold: true }
  Text { x: 66; y: 16; text: root.brain.engine !== "ollama" ? root.brain.names[root.brain.engine].toLowerCase() : root.brain.online ? "local" : "offline"; color: root.brain.engine !== "ollama" || root.brain.online ? c.dim : c.warn; font.family: c.font; font.pixelSize: 11 }
  Row {
    anchors { right: parent.right; rightMargin: 12; top: parent.top; topMargin: 8 }
    spacing: 8
    Btn { label: "SETTINGS"; onClicked: root.settings() }
    Btn { label: "X"; implicitWidth: 30; onClicked: root.closed() }
  }

  Rectangle {
    id: stage
    x: 12; y: 46; width: parent.width - 24; height: 180
    color: c.bg
    border.color: c.line
    radius: c.radius
    clip: true
    Image {
      anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter }
      width: 190; height: 190
      source: c.record
      visible: c.record !== ""
      smooth: true; mipmap: true
    }
    Repeater {
      model: c.record === "" ? 26 : 0
      delegate: Rectangle {
        required property int index
        readonly property bool east: index % 2 === 1
        x: (east ? stage.width - 96 : 8) + (index * 37) % 84
        y: 8 + (index * 53) % 160
        width: 5; height: 5
        color: index % 5 === 0 ? c.blue : c.line
      }
    }
    Image {
      anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
      width: 174; height: 174
      source: Qt.resolvedUrl("art/" + root.brain.mood + ".png")
      smooth: true; mipmap: true
    }
  }

  ListView {
    id: list
    anchors { left: parent.left; right: parent.right; top: stage.bottom; bottom: box.top; margins: 12 }
    clip: true
    spacing: 8
    model: root.brain.messages
    onCountChanged: Qt.callLater(positionViewAtEnd)
    onContentHeightChanged: Qt.callLater(positionViewAtEnd)
    delegate: Item {
      required property string who
      required property string text
      readonly property bool mine: who === "you"
      width: list.width
      height: bubble.height
      Rectangle {
        id: bubble
        anchors.right: parent.mine ? parent.right : undefined
        width: Math.min(words.implicitWidth + 20, list.width - 40)
        height: words.height + 14
        color: parent.mine ? c.tint : c.raised
        border.color: parent.mine ? c.blue : c.line
        radius: c.radius
        Text {
          id: words
          x: 10; y: 7
          width: bubble.width - 20
          text: bubble.parent.text
          textFormat: Text.PlainText
          wrapMode: Text.Wrap
          color: c.text
          font.family: c.font; font.pixelSize: 13
        }
      }
    }
  }
  Text {
    visible: list.count === 0
    anchors.centerIn: list
    width: list.width - 20
    horizontalAlignment: Text.AlignHCenter
    wrapMode: Text.Wrap
    text: !root.brain.cfg.chat ? "Chat is switched off in settings." : (root.brain.cfg.actions ? "Say hi, or try \"open steam\"." : "Say hi.") + (root.brain.fixer ? "\n\nSomething broken? Describe it and press FIX IT." : "")
    color: c.dim
    font.family: c.font; font.pixelSize: 12
  }

  Btn {
    id: fix
    visible: root.brain.fixer !== ""
    anchors { right: parent.right; bottom: parent.bottom; margins: 12 }
    implicitHeight: 38
    label: "FIX IT"
    onClicked: { root.brain.fix(input.text); input.text = "" }
  }

  Rectangle {
    id: box
    anchors { left: parent.left; right: fix.visible ? fix.left : parent.right; bottom: parent.bottom; margins: 12; rightMargin: fix.visible ? 8 : 12 }
    height: 38
    color: c.bg
    border.color: input.activeFocus ? c.blue : c.line
    radius: c.radius
    Text { x: 12; anchors.verticalCenter: parent.verticalCenter; text: ">"; color: c.blue; font.family: c.font; font.pixelSize: 14 }
    TextInput {
      id: input
      anchors { left: parent.left; leftMargin: 30; right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
      clip: true
      enabled: root.brain.cfg.chat
      maximumLength: 500
      color: c.text
      selectionColor: c.blue
      font.family: c.font; font.pixelSize: 13
      onAccepted: if (!root.brain.busy && text.trim()) { root.brain.send(text); text = "" }
      Keys.onEscapePressed: root.closed()
    }
  }
}
