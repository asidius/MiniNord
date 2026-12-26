#!/usr/bin/env python3
"""The worn record sleeve for the Vinyl and Gruvbox styles, after AsiCord Vinyl
(github.com/asidius/asicord): ring wear and grooves behind the window, paper
grain and frayed edges over it, and the little sleeve round Mini's words.

The two *_source.png textures are AsiCord Vinyl's own. Run after tools/style.py:
python3 tools/worn.py
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

ASSETS = Path(__file__).resolve().parent.parent / "assets"
SRC = ASSETS / "worn"
W, H = 420, 640
STYLES = {"vinyl": ((6, 6, 6), (211, 202, 191)), "gruvbox": ((22, 24, 25), (235, 219, 178))}
rng = np.random.default_rng(33)


def tinted(path, cream):
    """A texture's shape in this style's cream."""
    a = np.array(Image.open(path).convert("RGBA")).astype(np.float32)
    a[..., :3] *= np.array(cream) / np.array((211, 202, 191))
    return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))


def framed(src, cut, border, w, h):
    """CSS border-image with `round`: corners as they are, edges tiled a whole
    number of times."""
    n = src.width
    out = Image.new("RGBA", (w, h))
    k = border / cut

    def piece(box, size):
        return src.crop(box).convert("RGBa").resize(size, Image.LANCZOS).convert("RGBA")

    for x, sx in ((0, 0), (w - border, n - cut)):
        for y, sy in ((0, 0), (h - border, n - cut)):
            out.paste(piece((sx, sy, sx + cut, sy + cut), (border, border)), (x, y))
    for length, horizontal in ((w - 2 * border, True), (h - 2 * border, False)):
        count = max(1, round(length / ((n - 2 * cut) * k)))
        stops = [round(border + length * i / count) for i in range(count + 1)]
        for a, b in zip(stops, stops[1:]):
            if horizontal:
                out.paste(piece((cut, 0, n - cut, cut), (b - a, border)), (a, 0))
                out.paste(piece((cut, n - cut, n - cut, n), (b - a, border)), (a, h - border))
            else:
                out.paste(piece((0, cut, cut, n - cut), (border, b - a)), (0, a))
                out.paste(piece((n - cut, cut, n, n - cut), (border, b - a)), (w - border, a))
    return out


def noise(w, h):
    total = 0
    for cell, amp in ((4, 0.5), (2, 0.3), (1, 0.2)):
        small = rng.random((h // cell + 1, w // cell + 1)).astype(np.float32)
        total = total + amp * np.array(Image.fromarray(small).resize((w, h), Image.BILINEAR))
    return total


def sleeve(style, bg, cream):
    """Behind everything: Mini faint on the cover, the record's ring worn into
    it, and grooves rising from the bottom."""
    out = Image.new("RGBA", (W, H), (*bg, 255))
    art = Image.open(ASSETS / style / "story/secured.png").convert("RGBA").resize((380, 380), Image.LANCZOS)
    art.putalpha(art.getchannel("A").point(lambda a: a * 16 // 255))
    out.alpha_composite(art, (20, 170))

    s = 4   # drawn large, for smooth circles
    ring = Image.new("RGBA", (W * s, H * s))
    pen = ImageDraw.Draw(ring)

    def arc(cx, cy, r, width, alpha, start=0, end=360):
        box = [(cx - r) * s, (cy - r) * s, (cx + r) * s, (cy + r) * s]
        pen.arc(box, start, end, fill=(*cream, alpha), width=round(width * s))

    for width, alpha in ((16, 6), (8, 9)):
        arc(210, 360, 203, width, alpha)
    at = -90.0
    for dash, gap in ((118, 17), (54, 7), (172, 25)) :
        arc(210, 360, 200, 2, 22, at, at + dash * 360 / 393)
        at += (dash + gap) * 360 / 393
    for r in range(8, 520, 5):
        arc(210, 691, r, 1, 8)
    out.alpha_composite(ring.resize((W, H), Image.LANCZOS))
    return out.convert("RGB")


def over(style, cream):
    """Above everything: paper grain, the pressed cream edge and the fraying."""
    grain = np.zeros((H, W, 4), np.uint8)
    grain[..., :3] = cream
    grain[..., 3] = np.clip((noise(W, H) - 0.5) * 0.9, 0, 1) * 0.11 * 255
    out = Image.fromarray(grain)
    lines = Image.new("RGBA", (W, H))
    pen = ImageDraw.Draw(lines)
    pen.rounded_rectangle((8, 8, W - 9, H - 9), 6, outline=(*cream, 56))
    out.alpha_composite(lines)
    out.alpha_composite(framed(tinted(SRC / "edge_source.png", cream), 36, 14, W, H))
    return out


for style, (bg, cream) in STYLES.items():
    sleeve(style, bg, cream).save(ASSETS / style / "sleeve.png")
    over(style, cream).save(ASSETS / style / "over.png")
    tinted(SRC / "card_source.png", cream).save(ASSETS / style / "card.png")
