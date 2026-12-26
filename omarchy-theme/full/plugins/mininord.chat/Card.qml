import QtQuick

// Panel with pixel corner brackets. Clicks don't fall through it.
Rectangle {
  id: card
  Theme { id: t }
  color: t.panel
  border.color: t.line
  MouseArea { anchors.fill: parent }
  Image { anchors { fill: parent; margins: 1 } source: t.wear; fillMode: Image.Tile; visible: t.wear !== "" }
  Repeater {
    model: 4
    delegate: Item {
      required property int index
      readonly property bool r: index % 2 === 1
      readonly property bool b: index > 1
      x: r ? card.width : 0
      y: b ? card.height : 0
      Rectangle { x: parent.r ? -18 : -2; y: parent.b ? -1 : -2; width: 20; height: 3; color: t.blue }
      Rectangle { x: parent.r ? -1 : -2; y: parent.b ? -18 : -2; width: 3; height: 20; color: t.blue }
    }
  }
}
