<p align="center"><img src="docs/banner.png" alt="MiniNord" width="100%"></p>

<p align="center">
<a href="https://github.com/asidius/MiniNord/releases/latest"><b>Download</b></a> &nbsp;·&nbsp;
<a href="#install-windows-1011">Windows</a> &nbsp;·&nbsp;
<a href="#install-arch-cachyos-omarchy">Arch Linux</a> &nbsp;·&nbsp;
<a href="#omarchy-theme">Omarchy theme</a> &nbsp;·&nbsp;
<a href="#talk-to-mini-local-ai">Talk to Mini</a>
</p>

Small NordVPN (NordLynx/WireGuard) client. Unofficial: not made or endorsed by Nord.

**Status: in use on Windows. The Arch version and Omarchy extras are not yet confirmed on real hardware.**

<p align="center"><img src="docs/screenshots.png" alt="Story mode: not connected, connecting, secured and no internet (demo data)" width="100%"></p>

## Meet the squad
<p align="center"><img src="docs/squad.png" alt="The squad: Bouncer (kill switch), Plumber (leak protection), Twins (split tunnel), Translator (custom DNS)" width="100%"></p>

Turn a setting off and its guardian falls asleep.

## Playing with Mini
- She blinks, breathes and talks as her line appears
- Move the mouse over her: her eyes follow (when secured), or she looks up at you
- **Rub** to pet: head, ears, cheeks, under the chin. Petting comforts her while you're exposed
- **Click** to poke: ears, ribbons, hair, eyes, nose, cheeks, mouth, hands, star, cable. Each has its own answer
- Four quick clicks and she gets cross
- Click beside her, or the text box, for a new line
- Leave her alone while secured and she dozes off; move over her and she wakes with a start

New expressions: `assets/mini/make_parts.py` cuts the face parts out of `faces_source.webp` (see `assets/mini/sheet.png`).

## Features
- All countries and WireGuard servers, search, default server
- Start with Windows, auto connect
- Kill switch, leak protection (Nord DNS, IPv6 blocked), custom DNS, optional LAN access
- Story mode: Mini reacts to the connection, and her squad stands for the settings
- Split tunnel: chosen apps bypass the VPN
- Tray icon: the mascot in blue (secured), grey (no internet) or red (not connected), with pixel speech bubbles. Squad > Logo takes your own PNG (tinted to match) or ICO
- Linux: `mininord --connect` and `mininord --disconnect` from a script or keybinding
- Updates itself from GitHub releases when you press Install

## Install (Windows 10/11)
1. Uninstall the Mullvad app if installed (same split tunnel driver).
2. Download `MiniNord-Setup.exe` from the latest [release](https://github.com/asidius/MiniNord/releases/latest).
3. Run it, then open MiniNord from the Start menu.
4. Paste an access token: Nord Account > NordVPN > Advanced settings > Get access token.

Needs an active NordVPN subscription.

## Install (Arch, CachyOS, Omarchy)
Download `mininord-x86_64.pkg.tar.zst` from the latest [release](https://github.com/asidius/MiniNord/releases/latest), then in that folder:

    sudo pacman -U mininord-x86_64.pkg.tar.zst

Or build from a clone: `cd linux && makepkg -si`.

Open MiniNord from the app launcher. Your user must be in the `wheel` group. The window runs as you; a root service (`mininord.socket`) does the networking and stops when you quit the app. Updates, disconnecting and lowering protection ask for your password (needs a polkit agent). The tray icon needs a bar with a tray, such as Waybar.

Linux notes: split tunnel apps are picked from the running list; connections they had open before being added stay in the VPN until reopened.

## Omarchy theme

For Omarchy 4. Pick one. The top bar is the main difference.

**Theme only:** Omarchy's own bar, recoloured.

![Theme only](omarchy-theme/preview.png)

**Full:** Mini's bar, with her head button, square workspaces, VPN status and meters.

![Full version](omarchy-theme/full/preview.png)

<sub>Renders, not screenshots. Windows and popups are stand-ins. In the full version your other bar widgets stay.</sub>

| | Theme only | Full |
|---|:-:|:-:|
| Top bar | Omarchy's, recoloured | Mini's |
| Colours, five wallpapers, square blue borders | yes | yes |
| Bar, launcher, menu and notification colours | yes | yes |
| Mascot menu button, square workspaces, uppercase clock | | yes |
| VPN status, CPU/MEM/BAT meters | | yes |
| Corner brackets: focused window, menu, notifications, volume | | yes |
| Mascot in `fastfetch` | | yes |
| [Talk to Mini](#talk-to-mini-local-ai): local AI chat, reactions, actions, desktop sprite | | yes |

**Theme only**

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/install.sh | sh
```

**Full**

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
```

**Undo the full version** (restores your bar and `fastfetch` config; the theme stays)

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh
```

Run an install command again to update, or after Omarchy updates. The full version runs shell plugins and edits `~/.config/omarchy/shell.json` (backed up first). The VPN country, server name and VPN commands need the latest MiniNord app. Not yet tested on a real Omarchy desktop.

## Talk to Mini (local AI)

Mini can chat, react and run a few actions using a model on your own PC. Nothing is sent online. Needs Omarchy 4 and the **full** theme.

![Mini chat, settings and sprite](omarchy-theme/chat.png)

<sub>Test render with a stand-in model.</sub>

### Set up
1. Install the full theme:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
   ```
2. Open **Mini Settings** from the launcher and press **Set up Ollama**. It installs Ollama for your graphics card and downloads the model (about 3-4 GB).
3. Press **Super+Alt+M**, or right-click her head in the bar.

For the VPN commands, also update MiniNord to the latest release.

### Set up by hand
Instead of step 2, use the line for your graphics card:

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
| Look | Bar popup, or desktop sprite (corner, size, screen) |
| Chat | on / off |
| Reactions | VPN changes, low battery, Omarchy updates |
| Actions (off by default) | `open <app>`, volume, mute, lock, VPN connect/disconnect |
| Quiet in fullscreen | hides her and unloads the model |
| Unload after | 1, 5 or 30 minutes idle |

Only what you type can trigger an action, never the model. Windows cover the sprite unless **Stay above windows** is on.

### If she doesn't answer
- "Can't reach Ollama": run `systemctl status ollama`.
- "Don't have that model": run `ollama pull qwen3.5:4b`, then press **Refresh**.

## Security
- Keep the kill switch on. Without it, a hostile Wi-Fi network can route traffic around the VPN.
- **Block until connected** (off by default) extends the kill switch to start-up, so nothing gets out before the VPN is up.
- On Windows, install with `MiniNord-Setup.exe`. Settings and the VPN key are kept in Program Files; only administrators can read the key, and only the installed copy updates itself.
- On Arch the key is kept by the root service. Disconnecting or lowering protection asks for your password (needs a polkit agent), and only servers Nord confirms are used.
- Updates are checked against GitHub's checksum but not signed: whoever controls this GitHub account controls updates.
- The split tunnel driver and WireGuard library are the vendors' signed binaries.

## Limits
- The kill switch lifts when you disconnect or quit.
- Without **Block until connected**, it does not cover the time between boot and sign-in.
- After a crash the block stays on Arch until you connect or disconnect. On Windows, starting MiniNord lifts it unless it is about to auto connect.
- If **Block until connected** ever leaves you offline, open MiniNord and press Disconnect, or turn the setting off.
- On Windows, traffic from WSL and Hyper-V machines is filtered but has not been verified with them.

## Build
`cargo build --release --target x86_64-pc-windows-gnu` (needs mingw-w64). On Linux, `cargo run --features demo` opens a UI-only demo.

## Third-party files (`vendor/`, `assets/fonts/`)
- JetBrains Mono, SIL Open Font License 1.1.
- `wireguard.dll`: WireGuardNT, (c) WireGuard LLC, prebuilt binaries licence.
- `mullvad-split-tunnel.*`: Mullvad's signed driver, used under MPL-2.0. Source: https://github.com/mullvad/win-split-tunnel
