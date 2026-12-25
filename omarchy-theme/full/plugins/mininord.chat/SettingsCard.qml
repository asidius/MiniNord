import QtQuick

Card {
  id: root
  property var brain
  property var monitors: []
  signal closed()
  signal setup()
  readonly property var cfg: brain.cfg
  width: 820
  height: Math.min(body.height + 80, parent ? parent.height - 60 : 10000)
  Theme { id: c }
  focus: true
  Keys.onEscapePressed: root.closed()

  component Head: Text { color: c.blue; font.family: c.font; font.pixelSize: 12; font.bold: true; topPadding: 6 }
  component Choice: Row {
    id: choice
    property string label: ""
    property string key: ""
    property var options: []
    spacing: 6
    Text { width: 104; height: 30; verticalAlignment: Text.AlignVCenter; text: choice.label; color: c.text; font.family: c.font; font.pixelSize: 13 }
    Flow {
      width: 250
      spacing: 6
      Repeater {
        model: choice.options
        delegate: Btn {
          required property var modelData
          label: modelData[0]
          on: root.cfg[choice.key] === modelData[1]
          onClicked: root.brain.set(choice.key, modelData[1])
        }
      }
    }
  }
  component Switch: Item {
    id: sw
    property string label: ""
    property string hint: ""
    property string key: ""
    property int indent: 0
    width: parent.width
    height: hint ? 40 : 30
    Text { x: sw.indent; y: sw.hint ? 3 : 7; text: sw.label; color: c.text; font.family: c.font; font.pixelSize: 13 }
    Text { x: sw.indent; y: 23; visible: sw.hint !== ""; text: sw.hint; color: c.dim; font.family: c.font; font.pixelSize: 11 }
    Btn {
      anchors { right: parent.right; verticalCenter: parent.verticalCenter }
      implicitWidth: 52
      label: root.cfg[sw.key] ? "ON" : "OFF"
      on: root.cfg[sw.key]
      onClicked: root.brain.set(sw.key, !root.cfg[sw.key])
    }
  }

  Text { x: 20; y: 16; text: "MINI SETTINGS"; color: c.text; font.family: c.font; font.pixelSize: 15; font.bold: true }
  Btn { anchors { right: parent.right; rightMargin: 14; top: parent.top; topMargin: 10 } label: "DONE"; onClicked: root.closed() }

  Flickable {
    x: 20; y: 56
    width: parent.width - 40
    height: parent.height - 72
    contentHeight: body.height
    boundsBehavior: Flickable.StopAtBounds
    clip: true
    Row {
      id: body
      spacing: 20
     Column {
      width: 360
      spacing: 8

      Head { text: "WHERE SHE LIVES" }
      Choice { label: "Look"; key: "look"; options: [["Bar popup", "popup"], ["Desktop sprite", "sprite"]] }
      Choice { visible: root.cfg.look === "sprite"; label: "Corner"; key: "side"; options: [["Left", "left"], ["Right", "right"]] }
      Choice { visible: root.cfg.look === "sprite"; label: "Size"; key: "size"; options: [["Small", "small"], ["Medium", "medium"], ["Large", "large"]] }
      Choice {
        visible: root.cfg.look === "sprite" && root.monitors.length > 1
        label: "Screen"; key: "monitor"
        options: root.monitors.map(function(n) { return [n, n] })
      }
      Switch { visible: root.cfg.look === "sprite"; label: "Stay above windows"; key: "onTop" }

      Head { text: "HER BRAIN" }
      Text {
        width: parent.width
        wrapMode: Text.Wrap
        text: !root.brain.online ? "Ollama isn't running. Press Set up Ollama."
          : root.brain.models.length ? "Runs on this computer only." : "No model yet. Press Set up Ollama."
        color: root.brain.online && root.brain.models.length ? c.dim : c.warn
        font.family: c.font; font.pixelSize: 12
      }
      Choice {
        visible: root.brain.models.length > 0
        label: "Model"; key: "model"
        options: root.brain.models.map(function(n) { return [n, n] })
      }
      Choice { label: "Unload after"; key: "keep"; options: [["1 min", "1m"], ["5 min", "5m"], ["30 min", "30m"]] }
      Row {
        spacing: 8
        Btn { label: "SET UP OLLAMA"; onClicked: root.setup() }
        Btn { label: "REFRESH"; onClicked: root.brain.refresh() }
      }
     }
     Column {
      width: 380
      spacing: 8

      Head { text: "WHAT SHE DOES" }
      Switch { label: "Chat"; hint: "Talk to her"; key: "chat" }
      Switch { label: "Reactions"; hint: "She speaks up by herself"; key: "reactions" }
      Switch { visible: root.cfg.reactions; indent: 18; label: "VPN changes"; key: "reactVpn" }
      Switch { visible: root.cfg.reactions; indent: 18; label: "Low battery"; key: "reactBattery" }
      Switch { visible: root.cfg.reactions; indent: 18; label: "Omarchy updates"; key: "reactUpdates" }
      Switch { label: "Actions"; hint: "Open apps, volume, lock, VPN. Nothing else"; key: "actions" }
      Switch { label: "Quiet in fullscreen"; hint: "Hides her and frees the model for games"; key: "quiet" }
     }
    }
  }
}
