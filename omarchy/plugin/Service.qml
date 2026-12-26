import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland

// Ties Mini to the desktop: windows, settings file, events and actions.
Item {
  id: root

  property string panel: ""      // "", "chat" or "settings"
  property var server: null
  property bool appRunning: false
  property bool lowBattery: false
  property bool ready: false     // settings file read, safe to write
  property bool windowOpen: false

  readonly property string home: Quickshell.env("HOME")
  readonly property var screenNames: Quickshell.screens.map(function(s) { return s.name })
  function screenNamed(name) {
    var all = Quickshell.screens
    for (var i = 0; i < all.length; i++) if (all[i].name === name) return all[i]
    return all[0] || null
  }
  // One sprite, or one on every screen.
  readonly property var spriteScreens: mind.cfg.monitor === "all" ? Quickshell.screens : [screenNamed(mind.cfg.monitor)]
  readonly property int spriteWidth: Math.max(mind.cfg.size === "small" ? 180 : mind.cfg.size === "large" ? 340 : 260, 280)
  readonly property bool spriteShown: mind.cfg.look === "sprite" && !(mind.cfg.quiet && mind.fullscreen)

  // Set while the chat was opened from the pill on Shibumi's side bar.
  property string pinEdge: ""

  // on: the screen of the sprite that was clicked.
  function show(which, on) {
    pinEdge = ""
    var focused = Hyprland.focusedMonitor
    var beside = mind.cfg.look === "sprite" && which === "chat" && mind.cfg.monitor !== "all"
    overlay.screen = screenNamed(on || (beside ? mind.cfg.monitor : focused ? focused.name : ""))
    mind.refresh()
    panel = which
    Qt.callLater(function() { if (which === "chat") chatCard.focusInput(); else settingsCard.forceActiveFocus() })
  }

  function perform(kind, arg) {
    if (kind === "vpn") {
      Quickshell.execDetached(arg === "connect" ? ["mininord", "--tray", "--connect"] : ["mininord", "--disconnect"])
      return { text: arg === "connect" ? "Zipping up! Disguise coming up." : "Dropping the disguise.", mood: arg === "connect" ? "magic" : "worried" }
    }
    if (kind === "volume") {
      Quickshell.execDetached(["omarchy-audio-output-volume", arg])
      return { text: "Done.", mood: "happy" }
    }
    if (kind === "lock") {
      panel = ""
      Quickshell.execDetached(["omarchy-system-lock"])
      return { text: "Locked. I'll keep watch.", mood: "happy" }
    }
    if (arg === "browser" || arg === "terminal") {
      Quickshell.execDetached(["omarchy-launch-" + arg])
    } else if (arg === "settings") {
      Qt.callLater(show, "settings")
    } else {
      var app = DesktopEntries.heuristicLookup(arg)
      if (!app) return { text: "I can't find an app called " + arg + ".", mood: "worried" }
      app.execute()
    }
    return { text: "Opening " + arg + ".", mood: "happy" }
  }

  function announce(kind, what, detail) {
    var spoken = root.spriteShown && (mind.cfg.onTop || !root.windowOpen)
    // The app's speech bubble already says when the VPN comes and goes (or was
    // told to keep quiet), so no popup on top of it.
    if (!spoken && root.appRunning && (kind === "vpnOn" || kind === "vpnOff")) return
    mind.react(kind, what, function(text, mood) {
      var line = detail ? text + "\n" + detail : text
      // A sprite behind windows can't be seen, so notify instead.
      if (root.spriteShown && (mind.cfg.onTop || !root.windowOpen)) {
        var all = sprites.instances
        for (var i = 0; i < all.length; i++) all[i].figure.speak(line, mood)
        return
      }
      var icon = String(Qt.resolvedUrl("art/" + mood + ".png")).replace("file://", "")
      Quickshell.execDetached(["notify-send", "-i", icon, "Mini", line])
    })
  }
  function wants(key) { return mind.cfg.reactions && mind.cfg[key] }

  readonly property string agentScript: String(Qt.resolvedUrl("agent.sh")).replace("file://", "")
  function scanAgents() { agentList.running = true }
  function askAgent(agent, persona, message, done) {
    asker.done = done
    asker.command = ["sh", root.agentScript, agent, persona, message]
    asker.running = true
  }
  Process {
    id: agentList
    command: ["sh", root.agentScript, "list"]
    stdout: StdioCollector {
      onStreamFinished: {
        var rows = text.split("\n")
        mind.agentDefault = rows[0] || ""
        mind.agents = (rows[1] || "").split(" ").filter(function(a) { return a !== "" })
      }
    }
  }
  Process {
    id: asker
    property var done: null
    stdout: StdioCollector {
      onStreamFinished: {
        var cut = text.lastIndexOf("\n")
        var reply = asker.done
        asker.done = null
        if (reply) reply(text.slice(0, cut), Number(text.slice(cut + 1)))
      }
    }
  }

  function hand(agent, prompt) {
    panel = ""
    Quickshell.execDetached(["omarchy-agent", "--agent", agent].concat(prompt ? ["--prompt", prompt] : []))
  }

  Brain {
    id: mind
    hand: root.hand
    perform: root.perform
    ask: root.askAgent
    rescan: root.scanAgents
    onChanged: if (root.ready) file.setText(JSON.stringify(cfg, null, 2) + "\n")
    onFullscreenChanged: if (fullscreen && cfg.quiet) unload()
    Component.onCompleted: refresh()
  }

  FileView {
    id: file
    path: root.home + "/.config/omarchy/mininord-chat.json"
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: { mind.load(text()); root.ready = true }
    onLoadFailed: root.ready = true
  }

  IpcHandler {
    target: "mininord"
    function chat(): void { if (root.panel === "chat") root.panel = ""; else root.show("chat") }
    function settings(): void { root.show("settings") }
    function pin(edge: string): void {
      if (root.panel === "chat") { root.panel = ""; return }
      root.show("chat")
      root.pinEdge = edge
    }
  }

  // Keep trying while Ollama is down, so she wakes up once it starts.
  Timer { interval: 30000; running: !mind.online; repeat: true; onTriggered: mind.refresh() }

  Process {
    id: active
    command: ["hyprctl", "-j", "activewindow"]
    stdout: StdioCollector {
      onStreamFinished: {
        var w = null
        try { w = JSON.parse(text) } catch (e) {}
        root.windowOpen = !!(w && w.address)
        mind.fullscreen = !!(w && (w.fullscreen === true || w.fullscreen >= 2))
      }
    }
  }
  Timer { interval: 2000; running: true; repeat: true; onTriggered: active.running = true }

  Process {
    id: vpn
    // First line: is the app running (not the root service). Then the server.
    command: ["sh", "-c", "pgrep -u \"$(id -u)\" -x mininord >/dev/null && echo app || echo; [ -e /sys/class/net/mininord ] && sed -n 2p /run/mininord.status 2>/dev/null; true"]
    stdout: StdioCollector {
      onStreamFinished: {
        var lines = text.split("\n")
        root.appRunning = lines[0] === "app"
        var name = (lines[1] || "").trim()
        if (root.server !== null && name !== root.server && root.wants("reactVpn")) {
          if (name) root.announce("vpnOn", "The VPN just connected to " + name + ".", name)
          else root.announce("vpnOff", "The VPN just disconnected.", "")
        }
        root.server = name
      }
    }
  }
  Timer { interval: 3000; running: true; repeat: true; triggeredOnStart: true; onTriggered: vpn.running = true }

  Process {
    id: battery
    command: ["sh", "-c", "for b in /sys/class/power_supply/BAT*; do [ -e \"$b/capacity\" ] && echo \"$(cat \"$b/capacity\") $(cat \"$b/status\")\" && break; done; true"]
    stdout: StdioCollector {
      onStreamFinished: {
        var part = text.trim().split(" ")
        var low = part[1] === "Discharging" && Number(part[0]) <= 20
        if (low && !root.lowBattery && root.wants("reactBattery"))
          root.announce("battery", "The laptop battery is at " + part[0] + " percent.", part[0] + "%")
        root.lowBattery = low
      }
    }
  }
  Timer { interval: 60000; running: true; repeat: true; triggeredOnStart: true; onTriggered: battery.running = true }

  Process {
    id: updates
    command: ["omarchy-update-available"]
    stdout: StdioCollector {}
    onExited: function(code) { if (code === 0 && root.wants("reactUpdates")) root.announce("updates", "System updates are available.", "") }
  }
  // A few minutes after login, then every six hours.
  Timer { interval: 180000; running: true; onTriggered: { updates.running = true; again.start() } }
  Timer { id: again; interval: 21600000; repeat: true; onTriggered: updates.running = true }

  Variants {
    id: sprites
    model: root.spriteScreens
    PanelWindow {
      id: sprite
      required property var modelData
      property alias figure: her
      screen: modelData
      visible: root.spriteShown
      anchors { bottom: true; left: mind.cfg.side === "left"; right: mind.cfg.side === "right" }
      implicitWidth: her.width
      implicitHeight: her.height
      color: "transparent"
      exclusiveZone: 0  // stay clear of the bar, whichever edge it is on
      WlrLayershell.layer: mind.cfg.onTop ? WlrLayer.Top : WlrLayer.Bottom
      WlrLayershell.namespace: "mininord-sprite"
      mask: Region { item: her.body }
      MiniSprite {
        id: her
        brain: mind
        onClicked: { if (root.panel === "chat") root.panel = ""; else root.show("chat", sprite.modelData.name) }
      }
    }
  }

  PanelWindow {
    id: overlay
    visible: root.panel !== ""
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"
    exclusiveZone: 0  // stay clear of the bar, whichever edge it is on
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "mininord-chat"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    MouseArea { anchors.fill: parent; onClicked: root.panel = "" }

    ChatCard {
      id: chatCard
      brain: mind
      visible: root.panel === "chat"
      readonly property bool beside: mind.cfg.look === "sprite"
      height: Math.min(520, parent.height - 60)
      x: root.pinEdge ? (root.pinEdge === "left" ? 10 : parent.width - width - 10)
        : !beside ? 10 : mind.cfg.side === "left" ? root.spriteWidth + 10 : parent.width - width - root.spriteWidth - 10
      y: root.pinEdge ? (parent.height - height) / 2 : beside ? parent.height - height - 20 : 10
      onClosed: root.panel = ""
      onSettings: root.show("settings")
    }
    SettingsCard {
      id: settingsCard
      brain: mind
      monitors: root.screenNames
      visible: root.panel === "settings"
      anchors.centerIn: parent
      onClosed: root.panel = ""
      onSetup: {
        root.panel = ""
        Quickshell.execDetached(["omarchy-launch-floating-terminal-with-presentation",
          "sh '" + String(Qt.resolvedUrl("setup-ollama.sh")).replace("file://", "") + "'"])
      }
    }
  }
}
