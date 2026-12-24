<p align="center"><img src="docs/banner.png" alt="MiniNord" width="100%"></p>

<p align="center">
<a href="https://github.com/asidius/MiniNord/releases/latest"><b>Download</b></a> &nbsp;·&nbsp;
<a href="#install-windows-1011">Windows</a> &nbsp;·&nbsp;
<a href="#install-arch-cachyos-omarchy">Arch Linux</a>
</p>

Small NordVPN (NordLynx/WireGuard) client. Unofficial: not made or endorsed by Nord.

**Status: builds and unit tests pass. Not yet tested against a real Nord account.**

<p align="center"><img src="docs/screenshots.png" alt="Servers, split tunnel and settings screens (demo data)" width="100%"></p>

## Features
- All countries and WireGuard servers, search, default server
- Start with Windows, auto connect
- Kill switch, leak protection (Nord DNS, IPv6 blocked), optional LAN access
- Split tunnel: chosen apps bypass the VPN
- Tray icon: the mascot, blue hair when connected, grey when not. Settings > Tray logo takes your own PNG (tinted blue/grey) or ICO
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

Open MiniNord from the app launcher. Your user must be in the `wheel` group. The window runs as you; a root service (`mininord.socket`) does the networking and stops when you quit the app. Updates from the app ask for your password (needs a polkit agent). The tray icon needs a bar with a tray, such as Waybar.

Linux notes: split tunnel apps are picked from the running list; connections they had open before being added stay in the VPN until reopened.

## Omarchy theme

![MiniNord Omarchy theme](omarchy-theme/preview.png)

A matching theme for Omarchy 4. Installs the theme only, not the app:

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/install.sh | sh
```

Run it again to update. That is the theme only.

### Full concept

Theme plus the mascot button, square workspaces, VPN status, CPU/MEM/BAT meters, corner brackets (focused window, menu, notifications, volume) and the mascot in `fastfetch`:

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
```

Undo (restores your bar and fastfetch config):

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh
```

This runs shell plugins and edits `~/.config/omarchy/shell.json` (backed up first). The VPN country code and server name need the latest MiniNord app. Run the install again after Omarchy updates.

## Limits
- Kill switch does not cover the time between boot and sign-in.
- After a crash, starting MiniNord again removes the kill switch block. A reboot also clears it.

## Build
`cargo build --release --target x86_64-pc-windows-gnu` (needs mingw-w64). On Linux, `cargo run --features demo` opens a UI-only demo.

## Third-party files (`vendor/`, `assets/fonts/`)
- JetBrains Mono, SIL Open Font License 1.1.
- `wireguard.dll`: WireGuardNT, (c) WireGuard LLC, prebuilt binaries licence.
- `mullvad-split-tunnel.*`: Mullvad's signed driver, used under MPL-2.0. Source: https://github.com/mullvad/win-split-tunnel
