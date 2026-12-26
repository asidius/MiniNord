import QtQuick

QtObject {
  readonly property color bg: "#060606"
  readonly property color panel: "#0b0b0b"
  readonly property color raised: "#121211"
  readonly property color line: "#2c2a26"
  readonly property color text: "#e0d8cd"
  readonly property color dim: "#9a948a"
  readonly property color blue: "#d3cabf"
  readonly property color tint: "#23221f"
  readonly property color warn: "#d0ab70"
  // Textures, set by the Vinyl style.
  readonly property string wear: Qt.resolvedUrl("wear.png")
  readonly property string record: Qt.resolvedUrl("record.png")
  readonly property string card: Qt.resolvedUrl("card.png")
  readonly property int radius: 6
  readonly property string font: "JetBrainsMono Nerd Font"
}
