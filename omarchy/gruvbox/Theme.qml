import QtQuick

QtObject {
  readonly property color bg: "#161819"
  readonly property color panel: "#1d2021"
  readonly property color raised: "#282828"
  readonly property color line: "#3c3836"
  readonly property color text: "#ebdbb2"
  readonly property color dim: "#a89984"
  readonly property color blue: "#ebdbb2"
  readonly property color tint: "#3c3836"
  readonly property color warn: "#d79921"
  // Textures, set by the Vinyl style.
  readonly property string wear: Qt.resolvedUrl("wear.png")
  readonly property string record: Qt.resolvedUrl("record.png")
  readonly property string card: Qt.resolvedUrl("card.png")
  readonly property int radius: 6
  readonly property string font: "JetBrainsMono Nerd Font"
}
