# MiniNord

Small NordVPN (NordLynx/WireGuard) client for Windows 10/11 64-bit. Unofficial: not made or endorsed by Nord.

**Status: compiles and unit tests pass. Not yet tested on a real Windows PC or Nord account.**

## Install
1. Uninstall the Mullvad app if installed (same split tunnel driver).
2. Download `MiniNord-Setup.exe` from the latest [release](https://github.com/asidius/MiniNord/releases/latest).
3. Run it, then open MiniNord from the Start menu.
4. Paste an access token: Nord Account > NordVPN > Advanced settings > Get access token.

Needs an active NordVPN subscription.

## Features
- All countries and WireGuard servers, search, default server
- Start with Windows, auto connect
- Kill switch, leak protection (Nord DNS, IPv6 blocked), optional LAN access
- Split tunnel: chosen apps bypass the VPN
- Tray icon: the mascot, blue hair when connected, grey when not. Settings > Tray logo takes your own PNG (tinted blue/grey) or ICO
- Updates itself from GitHub releases when you press Install

## Limits
- Kill switch does not cover the time between boot and sign-in.
- After a crash, starting MiniNord again removes the kill switch block. A reboot also clears it.

## Build
`cargo build --release --target x86_64-pc-windows-gnu` (needs mingw-w64). On Linux, `cargo run` opens a UI-only demo.

## Third-party files (`vendor/`, `assets/fonts/`)
- JetBrains Mono, SIL Open Font License 1.1.
- `wireguard.dll`: WireGuardNT, (c) WireGuard LLC, prebuilt binaries licence.
- `mullvad-split-tunnel.*`: Mullvad's signed driver, used under MPL-2.0. Source: https://github.com/mullvad/win-split-tunnel
