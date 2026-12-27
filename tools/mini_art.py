#!/usr/bin/env python3
"""Build Mini's line art for the dark window.

The four full-body poses are cut from assets/source/full_body.png. Each one is taken as
a whole silhouette with everything inside it, so no facial feature can be dropped. The
busts and face discs in assets/art are ready-made and only used here for the icons.
Needs Pillow, numpy and opencv. Run from the repo root: python3 tools/mini_art.py
"""
from pathlib import Path
import cv2
import numpy as np
from PIL import Image

ASSETS = Path(__file__).resolve().parent.parent / "assets"
ART = ASSETS / "art"
LINE = (228, 228, 228)
HEIGHT = 810  # 1.5 x the tallest she is drawn
# Where each pose stands on the sheet, and the point between her eyes with their spacing.
POSES = {
    "jump": ((85, 195, 800, 1320), (517, 378), 73),
    "laugh": ((540, 440, 1465, 1225), (1150, 593), 66),
    "stand": ((1490, 185, 1905, 1365), (1658, 361), 72),
    "peace": ((1895, 195, 2550, 1355), (2317, 381), 66),
}


def cut(sheet, name, box, eyes, apart):
    x0, y0, x1, y1 = box
    rgba = sheet[y0:y1, x0:x1].astype(np.float32)
    grey = rgba[..., :3] @ [0.3, 0.59, 0.11]
    ink = rgba[..., 3] / 255 * np.clip((255 - grey) / 255, 0, 1)
    # Her outline: the biggest connected drawing, holes filled.
    solid = cv2.dilate((ink > 0.04).astype(np.uint8), np.ones((9, 9), np.uint8))
    _, labels, stats, _ = cv2.connectedComponentsWithStats(solid)
    biggest = 1 + int(np.argmax(stats[1:, cv2.CC_STAT_AREA]))
    contours, _ = cv2.findContours((labels == biggest).astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    inside = np.zeros_like(solid)
    cv2.drawContours(inside, contours, -1, 1, -1)
    alpha = (np.clip(ink * 4.5, 0, 1) ** 0.85) * inside
    ys, xs = np.nonzero(alpha > 0.1)
    left, top, right, bottom = xs.min(), ys.min(), xs.max() + 1, ys.max() + 1
    alpha = alpha[top:bottom, left:right]
    k = HEIGHT / alpha.shape[0]
    a = cv2.resize(alpha, (round(alpha.shape[1] * k), HEIGHT), interpolation=cv2.INTER_AREA)
    out = np.zeros((*a.shape, 4), np.uint8)
    out[..., :3] = LINE
    out[..., 3] = np.clip(a * 255 * 1.15, 0, 255)
    Image.fromarray(out).save(ART / f"{name}.png", optimize=True)
    ex, ey = (eyes[0] - x0 - left) * k, (eyes[1] - y0 - top) * k
    print(f"{name}: size {a.shape[1]} x {HEIGHT}, eyes {ex:.0f},{ey:.0f}, apart {apart * k:.0f}")


def disc(face, size, fill, line, ring=None):
    """A face drawn on a round badge."""
    big = size * 4
    yy, xx = np.mgrid[0:big, 0:big]
    r = np.hypot(xx - big / 2 + 0.5, yy - big / 2 + 0.5)
    out = np.zeros((big, big, 4), np.uint8)
    out[r <= big / 2] = (*fill, 255)
    if ring:
        out[(r <= big / 2) & (r > big * 0.45)] = (*ring, 255)
    im = Image.fromarray(out)
    a = Image.open(ART / face).convert("RGBA").getchannel("A")
    a = a.crop(a.getbbox())
    k = big * 0.82 / max(a.size)
    a = a.resize((round(a.width * k), round(a.height * k)), Image.LANCZOS)
    im.paste(Image.new("RGBA", a.size, (*line, 255)), ((big - a.width) // 2, (big - a.height) // 2 + big // 40), a)
    return im.resize((size, size), Image.LANCZOS)


def small(source, out, size):
    im = Image.open(ART / f"{source}.png").convert("RGBA")
    k = size / max(im.size)
    im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS).save(ART / f"{out}.png", optimize=True)


def main():
    sheet = np.array(Image.open(ASSETS / "source" / "full_body.png").convert("RGBA"))
    for name, spec in POSES.items():
        cut(sheet, name, *spec)
    # Small copies, averaged down here so no line of a face gets skipped on screen.
    for name in ["guard", "plumber", "reader", "twins"]:
        for src in [name, f"doze-{name}"]:
            small(src, f"thumb-{src}", 112)
        small(name, f"side-{name}", 270)
    for name in ["happy", "open", "smile", "smirk", "sparkle", "tears", "teary", "wink"]:
        small(f"{name}-disc", f"face-{name}", 84)
    # The bubble's three faces.
    for out, face in [("mascot", "smile-disc.png"), ("mascot_worried", "teary-disc.png"), ("mascot_sad", "tears-disc.png")]:
        (ASSETS / f"{out}.rgba").write_bytes(disc(face, 80, (24, 24, 24), LINE).tobytes())
    # The tray's face: only its lines, the app puts the state colour behind it.
    a = Image.open(ART / "smile-disc.png").convert("RGBA").getchannel("A")
    a = a.crop(a.getbbox())
    square = Image.new("L", (max(a.size),) * 2)
    square.paste(a, ((square.width - a.width) // 2, (square.height - a.height) // 2))
    (ASSETS / "tray.alpha").write_bytes(square.resize((64, 64), Image.LANCZOS).tobytes())
    icon = disc("smile-disc.png", 256, (24, 24, 24), LINE, ring=(92, 184, 155))
    icon.save(ASSETS / "app.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
    icon.save(ASSETS / "logo.png", optimize=True)
    icon.resize((128, 128), Image.LANCZOS).save(ASSETS.parent / "linux" / "mininord.png", optimize=True)


if __name__ == "__main__":
    main()
