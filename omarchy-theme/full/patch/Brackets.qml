import QtQuick
import qs.Commons
import qs.Commons as Commons

// HUD corners drawn over the edges of whatever this fills.
Item {
  id: root
  property color tint: Commons.Color.accent
  property int arm: 16
  property int thick: 3
  z: 100

  Repeater {
    model: 4
    Item {
      required property int index
      readonly property bool atRight: index % 2 === 1
      readonly property bool atBottom: index > 1
      Rectangle { x: atRight ? root.width - root.arm : 0; y: atBottom ? root.height - root.thick : 0; width: root.arm; height: root.thick; color: root.tint }
      Rectangle { x: atRight ? root.width - root.thick : 0; y: atBottom ? root.height - root.arm : 0; width: root.thick; height: root.arm; color: root.tint }
    }
  }
}
