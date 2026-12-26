import QtQuick

// Settings, the conversation and the model behind it. No Quickshell, so it can be tested alone.
Item {
  id: brain

  readonly property var defaults: ({
    look: "popup", side: "right", size: "medium", onTop: false, monitor: "",
    chat: true, reactions: true, reactVpn: true, reactBattery: true, reactUpdates: true,
    quiet: true, actions: false, brain: "auto", model: "qwen3.5:4b", keep: "5m"
  })
  property var cfg: defaults
  property string url: "http://127.0.0.1:11434"
  property bool fullscreen: false
  property bool online: false
  property var models: []
  property bool busy: false
  property string mood: "happy"
  property alias messages: log
  // Set by the host: perform(kind, arg) returns { text, mood }.
  property var perform: function(kind, arg) { return null }

  // Claude and Gemini CLIs on this computer, and Omarchy's default agent.
  property var agents: []
  property string agentDefault: ""
  // Set by the host: ask(agent, persona, message, done(text, status)) and rescan().
  property var ask: function(agent, persona, message, done) { done("", 127) }
  property var rescan: function() {}
  readonly property var names: ({ claude: "Claude", agy: "Gemini", ollama: "Ollama" })
  // What answers: her own choice, else Omarchy's agent if she can use it.
  readonly property string engine: cfg.brain !== "auto" ? cfg.brain
    : agents.indexOf(agentDefault) >= 0 ? agentDefault : "ollama"

  // Troubleshooting goes to Omarchy's own agent, with its usual access, in a
  // terminal. Only the FIX IT button starts it, never a model.
  property var hand: function(agent, prompt) {}
  readonly property string fixer: agents.indexOf(engine) >= 0 ? engine
    : agentDefault && agentDefault !== "-" ? agentDefault : agents[0] || ""
  function fix(input) {
    if (!fixer) return
    var text = String(input).trim()
    for (var i = log.count - 1; !text && i >= 0; i--)
      if (log.get(i).who === "you") text = log.get(i).text
    say("Opening " + (names[fixer] || fixer) + " in a terminal.", "magic")
    hand(fixer, text ? "Help me troubleshoot this on my Omarchy system: " + text : "")
  }

  signal changed()

  readonly property string persona: "You are Mini, a small cheerful cat-eared anime girl who guards the user's computer and VPN. "
    + "You are playful, a bit dramatic and kind. Answer in one or two short sentences. Never use emojis. "
    + "Start every reply with exactly one of these tags: [happy] [worried] [sad] [magic]. "
    + "You cannot do anything on the computer yourself and must never claim that you did."
    + (fixer ? " If they want something on this computer checked or fixed, tell them to press FIX IT." : "")

  readonly property var lines: ({
    vpnOn: ["Poof! We're invisible.", "All safe. I checked twice.", "Disguise on. Go do your thing.", "Guardian on duty. You relax.", "Encrypted and fabulous."],
    vpnOff: ["Psst... everyone can see us.", "No disguise? Bold. Very bold.", "Um... your IP is showing.", "Your provider is taking notes.", "I don't like it out here."],
    battery: ["I'm getting sleepy. Charger, please?", "Power is low. This is not a drill."],
    updates: ["New updates arrived. Fresh outfits for the system!", "Updates are waiting whenever you are."]
  })
  function pick(kind) {
    var l = lines[kind]
    return l[Math.floor(Math.random() * l.length)]
  }

  function load(text) {
    var saved = {}
    try { saved = JSON.parse(text) || {} } catch (e) {}
    var next = {}
    for (var k in defaults)
      next[k] = typeof saved[k] === typeof defaults[k] ? saved[k] : defaults[k]
    cfg = next
  }
  function set(key, value) {
    if (cfg[key] === value) return
    if (key === "model" || (key === "brain" && value !== "ollama")) unload()
    var next = {}
    for (var k in cfg) next[k] = cfg[k]
    next[key] = value
    cfg = next
    changed()
  }

  // Requests the user typed that Mini may carry out. The model never triggers these.
  function parseAction(text) {
    var s = String(text).toLowerCase().trim().replace(/[.!?]+$/, "")
    s = s.replace(/^((hey|hi|ok|okay),? +)?(mini,? +)?/, "").replace(/^(can|could|would|will) you +/, "")
         .replace(/^please +/, "").replace(/,? +(please|for me)$/, "")
    var m
    if (/^(dis)?connect( me| us)?( (to )?(the )?(vpn|mininord))?$/.test(s))
      return { kind: "vpn", arg: s.indexOf("dis") === 0 ? "disconnect" : "connect" }
    if ((m = s.match(/^(?:turn )?(?:the )?vpn (on|off)$/)) || (m = s.match(/^turn (on|off) (?:the )?vpn$/)))
      return { kind: "vpn", arg: m[1] === "on" ? "connect" : "disconnect" }
    if (/^(start|open) (the )?vpn$/.test(s)) return { kind: "vpn", arg: "connect" }
    if ((m = s.match(/^(?:turn )?(?:(?:it|the volume|volume) )?(up|down)$/)) && s !== "up" && s !== "down")
      return { kind: "volume", arg: m[1] === "up" ? "raise" : "lower" }
    if (s === "louder") return { kind: "volume", arg: "raise" }
    if (s === "quieter") return { kind: "volume", arg: "lower" }
    if (/^(un)?mute( (the )?(sound|volume|audio))?$/.test(s)) return { kind: "volume", arg: "mute-toggle" }
    if (/^lock( (the |my )?(screen|pc|computer))?$/.test(s)) return { kind: "lock", arg: "" }
    if ((m = s.match(/^(?:open|launch|start|fire up) (?:up )?(?:the |my |a )?([a-z0-9][a-z0-9 .+-]{1,29})$/)))
      return { kind: "open", arg: m[1] }
    return null
  }

  // Splits off the mood tag and drops anything Mini shouldn't show.
  function clean(raw) {
    var t = String(raw).replace(/<think>[\s\S]*?(<\/think>|$)/g, "")
    var found = t.match(/\[(happy|worried|sad|magic)\]/i)
    t = t.replace(/\[(happy|worried|sad|magic)\]/gi, "").replace(/^\s*\[[a-z]*$/i, "")
    t = t.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]|[\u2600-\u27BF]|\uFE0F|\u200D/g, "")
    // No markup: notifications could otherwise load remote images.
    t = t.replace(/[<>]/g, "")
    return { mood: found ? found[1].toLowerCase() : "", text: t.replace(/\s+/g, " ").trim() }
  }

  function say(text, face) {
    mood = face || "happy"
    log.append({ who: "mini", text: text })
  }

  function send(input) {
    var text = String(input).trim()
    if (!text || busy || !cfg.chat) return
    log.append({ who: "you", text: text })
    var wanted = cfg.actions ? parseAction(text) : null
    if (wanted) {
      var done = perform(wanted.kind, wanted.arg)
      if (done) { say(done.text, done.mood); return }
    }
    if (engine !== "ollama") { askAgent(); return }
    var history = [{ role: "system", content: persona }]
    for (var i = Math.max(0, log.count - 9); i < log.count; i++) {
      var m = log.get(i)
      history.push({ role: m.who === "you" ? "user" : "assistant", content: m.text })
    }
    busy = true
    log.append({ who: "mini", text: "..." })
    var at = log.count - 1
    chat.start(history, function(part) {
      var c = clean(part)
      if (c.mood) mood = c.mood
      if (c.text) log.setProperty(at, "text", c.text)
    }, function(full, status) {
      busy = false
      var c = clean(full)
      if (c.text) { online = true; mood = c.mood || "happy"; log.setProperty(at, "text", c.text); return }
      mood = "worried"
      log.setProperty(at, "text", status === 404
        ? "I don't have that model yet. Open settings and press Set up Ollama."
        : status === 0 ? "I can't reach Ollama. Open settings and press Set up Ollama."
        : "My head went blank. Ask me again?")
    })
  }

  function askAgent() {
    var who = engine
    var talk = []
    for (var i = Math.max(0, log.count - 9); i < log.count; i++) {
      var m = log.get(i)
      talk.push((m.who === "you" ? "User: " : "Mini: ") + m.text)
    }
    var message = talk.length === 1 ? log.get(log.count - 1).text
      : "Our conversation so far:\n" + talk.join("\n") + "\nReply as Mini to the last message only."
    busy = true
    log.append({ who: "mini", text: "..." })
    var at = log.count - 1
    ask(who, persona, message, function(full, status) {
      busy = false
      var c = clean(full)
      if (status === 0 && c.text) { mood = c.mood || "happy"; log.setProperty(at, "text", c.text); return }
      mood = "worried"
      log.setProperty(at, "text", status === 124 ? names[who] + " took too long. Ask me again?"
        : "I couldn't reach " + names[who] + ". Sign in from the robot button in the bar, then ask again.")
    })
  }

  // A remark about something that happened; a canned line if the model can't answer quickly.
  function react(kind, what, done) {
    var fallback = pick(kind)
    var face = kind === "vpnOn" ? "happy" : kind === "vpnOff" ? "worried" : kind === "battery" ? "sad" : "magic"
    if (engine !== "ollama" || !online || busy || remark.running || (cfg.quiet && fullscreen)) { done(fallback, face); return }
    remark.start([{ role: "system", content: persona },
                  { role: "user", content: "Event: " + what + " Tell me in one very short sentence." }],
      function(part) {},
      function(full, status) {
        var c = clean(full)
        done(c.text && c.text.length <= 120 ? c.text : fallback, face)
      })
  }

  function refresh() {
    rescan()
    var x = new XMLHttpRequest()
    x.onreadystatechange = function() {
      if (x.readyState !== XMLHttpRequest.DONE) return
      var found = []
      try {
        var list = JSON.parse(x.responseText).models
        for (var i = 0; i < list.length; i++)
          // Cloud models would send the chat off this computer.
          if (!list[i].remote_host && !/cloud$/.test(list[i].name) && !/embed/.test(list[i].name))
            found.push(list[i].name)
      } catch (e) {}
      online = x.status === 200
      models = found
      if (found.length && found.indexOf(cfg.model) < 0) set("model", found[0])
    }
    x.open("GET", url + "/api/tags")
    x.send()
  }

  // Frees the graphics memory straight away.
  function unload() {
    if (!online) return
    var x = new XMLHttpRequest()
    x.open("POST", url + "/api/generate")
    x.send(JSON.stringify({ model: cfg.model, keep_alive: 0 }))
  }

  ListModel { id: log }

  component Request: Item {
    id: req
    property var xhr: null
    property var finish: null
    property int limit: 60000
    property var owner: null
    readonly property bool running: xhr !== null

    function reply(text) {
      var out = ""
      var rows = text.split("\n")
      for (var i = 0; i < rows.length; i++) {
        try { var j = JSON.parse(rows[i]); if (j.message) out += j.message.content } catch (e) {}
      }
      return out
    }
    function end(status) {
      if (!xhr) return
      var x = xhr, f = finish
      var text = ""
      try { text = reply(x.responseText) } catch (e) {}
      xhr = null
      timer.stop()
      if (x.readyState !== XMLHttpRequest.DONE) x.abort()
      f(text, status)
    }
    function start(messages, partial, done) {
      var x = new XMLHttpRequest()
      xhr = x
      finish = done
      x.onreadystatechange = function() {
        if (req.xhr !== x) return
        if (x.readyState === XMLHttpRequest.LOADING) partial(req.reply(x.responseText))
        else if (x.readyState === XMLHttpRequest.DONE) req.end(x.status)
      }
      x.open("POST", req.owner.url + "/api/chat")
      x.send(JSON.stringify({ model: req.owner.cfg.model, messages: messages, stream: true, think: false,
        keep_alive: req.owner.cfg.keep, options: { num_predict: 100, temperature: 0.9 } }))
      timer.restart()
    }
    Timer { id: timer; interval: req.limit; onTriggered: req.end(-1) }
  }

  Request { id: chat; owner: brain }
  Request { id: remark; owner: brain; limit: 8000 }
}
