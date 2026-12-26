import QtQuick

// Panel with pixel corner brackets, or a frayed sleeve edge in the worn styles.
// Clicks don't fall through it.
Rectangle {
  id: card
  Theme { id: t }
  color: t.panel
  border.color: t.line
  radius: t.radius
  MouseArea { anchors.fill: parent }
  Image { anchors { fill: parent; margins: 1 } source: t.wear; fillMode: Image.Tile; visible: t.wear !== "" }
  BorderImage {
    anchors.fill: parent
    visible: t.card !== ""
    source: t.card
    border { left: 9; right: 9; top: 9; bottom: 9 }
    horizontalTileMode: BorderImage.Round
    verticalTileMode: BorderImage.Round
  }
  Repeater {
    model: t.card === "" ? 4 : 0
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
