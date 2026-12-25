# MiniNord theme for Omarchy

Omarchy 4. Two versions; the top bar is the main difference.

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

Five wallpapers: Mini, the squad, Mini transforming, the original Mini and plain pixels. Switch between them with Omarchy's background picker.

## Full

Mini's bar, with her head button, square workspaces, VPN status and meters.

![full version](full/preview.png)

<sub>Render, not a screenshot.</sub>

Theme plus the mascot button, square workspaces, VPN status, Mini's VPN notifications, CPU/MEM/BAT meters, corner brackets (focused window, menu, notifications, volume) and the mascot in `fastfetch`:

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
```

Undo (restores your bar and fastfetch config):

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh
```

This runs shell plugins and edits `~/.config/omarchy/shell.json` (backed up first). The VPN country code and server name need the latest MiniNord app. Run the install again after Omarchy updates.
