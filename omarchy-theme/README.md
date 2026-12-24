# MiniNord theme for Omarchy

![preview](preview.png)

Omarchy 4. Install the theme only:

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/install.sh | sh
```

Run it again to update. Or from a clone of this repo:

```sh
./omarchy-theme/install.sh
```

This installs colours, wallpapers, window borders and shell colours only.

## Full concept

![full version](full/preview.png)

<sub>Render, not a screenshot.</sub>

Theme plus the mascot button, square workspaces, VPN status, CPU/MEM/BAT meters, corner brackets (focused window, menu, notifications, volume) and the mascot in `fastfetch`:

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/install.sh | sh
```

Undo (restores your bar and fastfetch config):

```sh
curl -fsSL https://raw.githubusercontent.com/asidius/MiniNord/main/omarchy-theme/full/uninstall.sh | sh
```

This runs shell plugins and edits `~/.config/omarchy/shell.json` (backed up first). The VPN country code and server name need the latest MiniNord app. Run the install again after Omarchy updates.
