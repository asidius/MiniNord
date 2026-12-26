# MiniNord theme for Omarchy

Omarchy 4. Two versions; the top bar is the main difference.

## Vinyl style

Add `--vinyl` to either version for Mini's other look: brown hair, autumn eyes, tanned skin, on worn records.

![Vinyl style](vinyl/preview.png)

```sh
# Full
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh -s -- --vinyl

# Theme only
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/install.sh | sh -s -- --vinyl
```

The full version also switches the MiniNord app to Vinyl (needs app 1.0.4 or newer). Run without `--vinyl` to go back.

## Theme only

Omarchy's own bar, recoloured.

![theme only](preview.png)

<sub>Render, not a screenshot.</sub>

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/install.sh | sh
```

Run it again to update. Or from a clone of this repo:

```sh
./omarchy-theme/install.sh
```

This installs colours, wallpapers, window borders and shell colours only.

**Helium is left unthemed.** Omarchy's browser colour policy would otherwise recolour it and show "managed by your organisation". The installer starts Helium with `/etc/chromium/policies` hidden, so no system policy applies to it. Chromium is unaffected. To undo, delete `~/.local/bin/helium*-unthemed` and `~/.local/share/applications/helium*.desktop` (restore the `.orig` copy if there is one).

Four wallpapers: Mini, the squad, Mini connecting and plain pixels. Switch between them with Omarchy's background picker.

## Full

Mini's bar, with her head button, square workspaces, VPN status and meters.

![full version](full/preview.png)

<sub>Render, not a screenshot.</sub>

Theme plus the mascot button, square workspaces, VPN status, CPU/MEM/BAT meters, corner brackets (focused window including its title bar, menu, notifications, volume; hidden while a window is dragged), the mascot in `fastfetch` and in every new terminal (bash, zsh, fish; her picture needs kitty, Ghostty or foot), and [Talk to Mini](#talk-to-mini):

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
```

## Talk to Mini

Part of the full version. She answers with whichever you pick in **Mini Settings**:

- **Claude** or **Gemini**, using the sign-in from Omarchy's agents panel (the robot button in the bar). Chats go to Anthropic or Google and count against your plan. Claude can search the web, and has no other tools. Gemini's CLI has no such switch, so it runs in plan mode in an empty folder.
- **[Ollama](https://ollama.com)**, a local model, so chats stay on your PC.

Until you pick, she uses Omarchy's default agent if it is Claude or Gemini, otherwise Ollama. Her remarks about VPN, battery and updates are never sent to Claude or Gemini.

**FIX IT** (in her chat) opens Omarchy's own agent in a terminal with what you typed, or your last message. It has the same access as any Omarchy agent: it can read files and run commands. Omarchy starts Claude in auto mode, and Gemini without asking before anything.

![Mini chat, settings and sprite](chat.png)

<sub>Test render with a stand-in model. You see one window at a time on the desktop.</sub>

- **Open her:** Super+Alt+M, or right-click her head in the bar.
- **Set up:** open **Mini Settings** from the launcher and for Ollama press **Set up Ollama** (installs from the official repos and downloads `qwen3.5:4b`, about 3-4 GB).
- **Look:** bar popup, or a sprite on your desktop (corner, size, one screen or all). Windows cover the sprite unless **Stay above windows** is on.
- **Chat:** talk to her.
- **Reactions:** VPN changes, low battery, Omarchy updates.
- **Actions** (off until you switch it on): `open <app>`, volume up/down, mute, lock, VPN connect/disconnect. Only what you type can trigger them, never the model. VPN needs the latest MiniNord app.
- **Quiet in fullscreen:** hides her and unloads the model while you play.

Undo (restores your bar and fastfetch config, removes the greeting):

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh
```

This runs shell plugins and edits `~/.config/omarchy/shell.json` (backed up first). The VPN country code and server name need the latest MiniNord app. Run the install again after Omarchy updates.
