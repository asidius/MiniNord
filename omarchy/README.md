# Mini for Omarchy

Her chat, agent and desktop sprite, as an add-on for Omarchy 4. Your theme and bar stay as they are.

![Mini chat, settings and sprite](chat.png)

<sub>Render, not a screenshot.</sub>

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy/install.sh | sh

# Vinyl style: brown hair, autumn eyes, on worn records
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy/install.sh | sh -s -- --vinyl

# Gruvbox style: ink drawing in Gruvbox colours, on worn records
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy/install.sh | sh -s -- --gruvbox
```

Click her face in the bar, press **Super+Alt+M**, or click the desktop sprite. Right-click the face (or use **Mini Settings** in the launcher) for settings. Works with Shibumi Shell. Run the command again to update; `--nord` goes back to the blue look.

**Shibumi V3 side bar:** turn on **Shibumi side bar** in Mini Settings to put her face above the clock. It edits one Shibumi file, so turn it off before updating Shibumi.

The installer also removes the MiniNord theme and bar from earlier versions, if you have them.

Remove:

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy/uninstall.sh | sh
```

See [Talk to Mini](../README.md#chat) for brains (Claude, Gemini, Ollama), settings and fixes.
