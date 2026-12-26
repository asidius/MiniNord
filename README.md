<p align="center"><img src="docs/banner.png" alt="MiniNord" width="100%"></p>

<p align="center"><b>A small NordVPN app with a guardian who keeps you company.</b><br>
<sub>Windows 10/11 and Arch Linux. Unofficial: not made or endorsed by Nord. You need your own NordVPN subscription.</sub></p>

<p align="center">
<a href="https://github.com/asidius/MiniNord/releases/latest/download/MiniNord-Setup.exe"><img src="docs/btn-windows.png" alt="Download for Windows" width="260"></a>
&nbsp;
<a href="https://github.com/asidius/MiniNord/releases/latest/download/mininord-x86_64.pkg.tar.zst"><img src="docs/btn-arch.png" alt="Download for Arch Linux" width="260"></a>
</p>

<p align="center">
<a href="#start">Get started</a> &nbsp;·&nbsp;
<a href="#use">Using it</a> &nbsp;·&nbsp;
<a href="#squad">The squad</a> &nbsp;·&nbsp;
<a href="#mini">Play with Mini</a> &nbsp;·&nbsp;
<a href="#omarchy">Omarchy</a> &nbsp;·&nbsp;
<a href="#chat">Talk to Mini</a> &nbsp;·&nbsp;
<a href="#help">Help</a>
</p>

<p align="center"><img src="docs/screenshots.png" alt="Not connected, connecting, secured and no internet (demo data)" width="100%"></p>

<a name="start"></a>
<p><img src="docs/h-start.png" alt="Get started" width="100%"></p>

<p align="center"><img src="docs/steps.png" alt="1 Install. 2 Sign in with your Nord access token. 3 Press Hide us." width="100%"></p>

**Your access token:** Nord Account > NordVPN > Advanced settings > Get access token. Paste it into MiniNord only.

**Windows**

1. Uninstall the Mullvad app if you have it (it uses the same split tunnel driver).
2. Run `MiniNord-Setup.exe`, then open MiniNord from the Start menu.

**Arch, CachyOS, Omarchy**

```sh
sudo pacman -U mininord-x86_64.pkg.tar.zst
```

Then open MiniNord from the app launcher. You need to be in the `wheel` group.

> The Arch version and Omarchy extras are not yet confirmed on real hardware.

<a name="use"></a>
<p><img src="docs/h-use.png" alt="Using it" width="100%"></p>

<p align="center"><img src="docs/tabs.png" alt="The Story, Servers and Squad tabs" width="100%"></p>

| Tab | What you do there |
|---|---|
| **Story** | Connect, disconnect, pause for 5, 15 or 60 minutes, see your IP, time and data used |
| **Servers** | Pick a country or server, search, set your default, mark favourites with **FAV** |
| **Squad** | All the settings, updates and **Copy report** |

**The tray icon tells you where you stand:**

<p align="center"><img src="docs/tray.png" alt="Blue: secured. Grey: connected, no internet. Red: not connected." width="100%"></p>

**Right-click the tray icon** for your favourites, the last servers you used, and pause.

**Lowest ping** (top of **Servers**, or inside a country) times the nearby servers from your PC and takes the quickest. It can only measure while disconnected, so disconnect first, then pick it.

**It looks after itself.** If a server passes no traffic, MiniNord moves to another, twice at most. After sleep it goes back to the same server. A pause lifts the kill switch until it reconnects.

**Want it hands-off?** In **Squad**, turn on **Start with Windows** (**Start at login** on Linux) and **Auto connect**.

<a name="squad"></a>
<p><img src="docs/h-squad.png" alt="The squad" width="100%"></p>

<p align="center"><img src="docs/squad.png" alt="Bouncer, Plumber, Twins and Translator" width="100%"></p>

| Guardian | Setting | What it does |
|---|---|---|
| **Bouncer** | Kill switch | No VPN, no internet |
| **Plumber** | Leak protection | Keeps DNS in the VPN, blocks IPv6 |
| **Twins** | Split tunnel | Apps you choose skip the VPN. Restart an app after adding it |
| **Translator** | Custom DNS | Use your own DNS, such as `9.9.9.9` |

A sleeping guardian means that setting is off. **Squad** also has **Allow local network**, **Block until connected**, **Quiet Mini** (no bubbles or notifications), your own tray logo, and updates. MiniNord checks for updates by itself and Mini tells you, in the app and in a speech bubble. On Arch the bubble sits at the top right, on Hyprland, Sway and KDE. Without layer-shell (GNOME), updates arrive as a notification. Nothing installs until you press **Install Update**.

<a name="mini"></a>
<p><img src="docs/h-mini.png" alt="Play with Mini" width="100%"></p>

| You | She |
|---|---|
| Move the mouse over her | Follows you with her eyes |
| Rub head, ears, cheeks or chin | Enjoys the pats (and is comforted if you're exposed) |
| Click ears, ribbons, nose, hands, zipper and more | Has a different answer for each |
| Click four times quickly | Gets cross |
| Click beside her, or her text box | Says something new |
| Leave her alone while secured | Dozes off |
| Stay up late, stay connected for hours, or open her on a holiday | Has something to say about it |

<a name="omarchy"></a>
<p><img src="docs/h-omarchy.png" alt="Omarchy theme" width="100%"></p>

For Omarchy 4. Pick one.

| Theme only | Full |
|:-:|:-:|
| ![Theme only](omarchy-theme/preview.png) | ![Full version](omarchy-theme/full/preview.png) |
| Omarchy's bar in Mini's colours | Mini's own bar, VPN status, meters and local AI chat |

<sub>Renders, not screenshots.</sub>

```sh
# Theme only
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/install.sh | sh

# Full
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
```

### Vinyl style

Mini's other look: brown hair, autumn eyes, tanned skin, on worn records.

![Vinyl style](omarchy-theme/vinyl/preview.png)

```sh
# Full, in Vinyl
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh -s -- --vinyl
```

`sh -s -- --vinyl` also works on the theme-only line. In the app (Windows and Arch), switch it under **Squad > Vinyl style**; the full Omarchy install sets this for you. Run an installer without `--vinyl` to go back.

<details>
<summary><b>Everything in each version, and how to undo</b></summary>

| | Theme only | Full |
|---|:-:|:-:|
| Top bar | Omarchy's, recoloured | Mini's |
| Colours, four wallpapers, square blue borders | yes | yes |
| Bar, launcher, menu and notification colours | yes | yes |
| Mascot menu button, square workspaces, uppercase clock | | yes |
| VPN status, CPU/MEM/BAT meters | | yes |
| Corner brackets: focused window, menu, notifications, volume | | yes |
| Mascot in `fastfetch` and new terminals | | yes |
| [Talk to Mini](#chat): local AI chat, reactions, actions, desktop sprite | | yes |

**Undo the full version** (restores your bar and `fastfetch` config; the theme stays)

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh
```

Run an install command again to update, or after Omarchy updates. The full version runs shell plugins and edits `~/.config/omarchy/shell.json` (backed up first). The VPN country, server name and VPN commands need the latest MiniNord app. Not yet tested on a real Omarchy desktop.

</details>

<a name="chat"></a>
<p><img src="docs/h-chat.png" alt="Talk to Mini" width="100%"></p>

Mini can chat, react and run a few actions, using Claude, Gemini or a model on your own PC. Needs the **full** Omarchy theme.

![Mini chat, settings and sprite](omarchy-theme/chat.png)

1. Install the full theme (above).
2. Open **Mini Settings** and pick her brain:
   - **Claude** or **Gemini**: sign in first from the robot button in Omarchy's bar. Chats leave your PC and count against your plan.
   - **Ollama**: press **Set up Ollama** (about 3-4 GB). Chats stay on your PC.
3. Press **Super+Alt+M**, or right-click her head in the bar.

<details>
<summary><b>Manual setup, settings and fixes</b></summary>

### Set up Ollama by hand
Instead of the button, use the line for your graphics card:

```sh
sudo pacman -S ollama-rocm   # AMD
sudo pacman -S ollama-cuda   # NVIDIA
```

Then:

```sh
sudo systemctl enable --now ollama
ollama pull qwen3.5:4b
```

Press **Refresh** in Mini Settings. Any other model you pull shows up there too.

### Settings
| Setting | Choices |
|---|---|
| Look | Bar popup, or desktop sprite (corner, size, one screen or all) |
| Use | Claude, Gemini or Ollama |
| FIX IT (in chat) | Opens Omarchy's agent in a terminal to troubleshoot, with full agent access |
| Chat | on / off |
| Reactions | VPN changes, low battery, Omarchy updates |
| Actions (off by default) | `open <app>`, volume, mute, lock, VPN connect/disconnect |
| Quiet in fullscreen | hides her and unloads the model |
| Unload after | 1, 5 or 30 minutes idle |

Only what you type can trigger an action, never the model. Windows cover the sprite unless **Stay above windows** is on.

### If she doesn't answer
- "Can't reach Ollama": run `systemctl status ollama`.
- "Couldn't reach Claude" or Gemini: sign in from the robot button in the bar, then ask again.
- "Don't have that model": run `ollama pull qwen3.5:4b`, then press **Refresh**.

</details>

<a name="help"></a>
<p><img src="docs/h-help.png" alt="Help" width="100%"></p>

| Problem | Fix |
|---|---|
| No internet | Open MiniNord and press **Disconnect**. That lifts the kill switch |
| Some sites are slow or don't load | **Squad > Translator** on, enter `9.9.9.9`, **Apply** |
| "Disconnect the NordVPN app first" | Close Nord's own app. Both use the same VPN address |
| Windows asks for permission when you open it | It needs admin for the firewall, so it asks once when it starts. Opening it again while it runs doesn't ask |
| Something went wrong | **Squad > Copy report**, then paste it wherever you're asking for help. No keys, tokens or your own IP in it |
| Script or keybinding (Linux) | `mininord --connect`, `mininord --disconnect` |

<details>
<summary><b>Security and limits</b></summary>

- Keep the kill switch on. Without it, a hostile Wi-Fi network can route traffic around the VPN.
- **Block until connected** (off by default) extends the kill switch to start-up, so nothing gets out before the VPN is up.
- On Windows, install with `MiniNord-Setup.exe`. Settings and the VPN key are kept in Program Files; only administrators can read the key, and only the installed copy updates itself.
- On Arch the key is kept by the root service. Disconnecting or lowering protection asks for your password (needs a polkit agent), and only servers Nord confirms are used.
- Updates are checked against GitHub's checksum but not signed: whoever controls this GitHub account controls updates.
- The split tunnel driver and WireGuard library are the vendors' signed binaries.

**Limits**

- The kill switch lifts when you disconnect, pause or quit.
- Without **Block until connected**, it does not cover the time between boot and sign-in.
- After a crash the block stays on Arch until you connect or disconnect. On Windows, starting MiniNord lifts it unless it is about to auto connect.
- If **Block until connected** ever leaves you offline, open MiniNord and press Disconnect, or turn the setting off.
- On Windows, traffic from WSL and Hyper-V machines is filtered but has not been verified with them.

</details>

<details>
<summary><b>Build it yourself, and third-party files</b></summary>

`cargo build --release --target x86_64-pc-windows-gnu` (needs mingw-w64). On Linux, `cargo run --features demo` opens a UI-only demo.

From a clone on Arch: `cd linux && makepkg -si`.

Art: `tools/readme_art.py` draws the README graphics; `assets/mini/make_parts.py` cuts Mini's face parts; `tools/vinyl.py`, `tools/vinyl_full.py` then `tools/vinyl_theme.py` build the Vinyl style.

**Third-party files** (`vendor/`, `assets/fonts/`)

- JetBrains Mono, SIL Open Font License 1.1.
- `wireguard.dll`: WireGuardNT, (c) WireGuard LLC, prebuilt binaries licence.
- `mullvad-split-tunnel.*`: Mullvad's signed driver, used under MPL-2.0. Source: https://github.com/mullvad/win-split-tunnel

</details>
