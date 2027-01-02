#!/usr/bin/env python3
"""Make every icon from the logo in assets/source, which is only cropped and scaled.

Needs Pillow. Run from anywhere: python3 tools/icons.py
"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"


def mark():
    """The logo, cropped to the drawing and squared."""
    im = Image.open(ASSETS / "source" / "logo.png").convert("RGBA")
    im = im.crop(im.getchannel("A").point(lambda v: 255 if v > 25 else 0).getbbox())
    side = max(im.size)
    out = Image.new("RGBA", (side, side))
    out.paste(im, ((side - im.width) // 2, (side - im.height) // 2))
    return out


def main():
    logo = mark()
    # The window: the sidebar, and the large one on the Home screen.
    (ASSETS / "mark.rgba").write_bytes(logo.resize((80, 80), Image.LANCZOS).tobytes())
    logo.resize((600, 600), Image.LANCZOS).save(ASSETS / "emblem.png", optimize=True)
    # The tray colours a tile behind the shape.
    tray = Image.new("RGBA", (64, 64))
    tray.paste(logo.resize((56, 56), Image.LANCZOS), (4, 4))
    (ASSETS / "tray.alpha").write_bytes(tray.getchannel("A").tobytes())
    # The app icon sits on a near-black tile, so it shows on any taskbar.
    tile = Image.new("RGBA", (1024, 1024))
    ImageDraw.Draw(tile).rounded_rectangle((0, 0, 1023, 1023), 180, fill=(14, 14, 14, 255))
    tile.alpha_composite(logo.resize((780, 780), Image.LANCZOS), (122, 122))
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [tile.resize((n, n), Image.LANCZOS) for n in sizes]
    frames[-1].save(ASSETS / "app.ico", sizes=[(n, n) for n in sizes], append_images=frames[:-1])
    frames[-1].save(ASSETS / "logo.png", optimize=True)
    frames[-2].save(ROOT / "linux" / "mininord.png", optimize=True)


if __name__ == "__main__":
    main()
