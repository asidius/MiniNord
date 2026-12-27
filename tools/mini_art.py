#!/usr/bin/env python3
"""Cut Mini out of the two original sheets in assets/source.

Nothing is redrawn, filled, recoloured or boosted: the pixels and their transparency are
the sheet's own. Poses are cropped out, labels are left behind, and copies are only scaled.
Needs Pillow, numpy and opencv. Run from the repo root: python3 tools/mini_art.py
"""
from pathlib import Path
import cv2
import numpy as np
from PIL import Image, ImageDraw

ASSETS = Path(__file__).resolve().parent.parent / "assets"
ART = ASSETS / "art"
HEIGHT = 810  # 1.5 x the tallest she is drawn
# Where each pose stands on the sheet.
POSES = {
    "jump": (85, 195, 800, 1320),
    "laugh": (540, 440, 1465, 1225),
    "stand": (1490, 185, 1905, 1365),
    "peace": (1895, 195, 2550, 1355),
}


def save(rgba, name):
    im = Image.fromarray(rgba)
    im = im.crop(im.getchannel("A").point(lambda v: 255 if v > 25 else 0).getbbox())
    return im, ART / f"{name}.png"


def cut(sheet, name, box):
    """A full-body pose: her own outline and everything inside it."""
    x0, y0, x1, y1 = box
    rgba = sheet[y0:y1, x0:x1].copy()
    solid = cv2.dilate((rgba[..., 3] > 10).astype(np.uint8), np.ones((9, 9), np.uint8))
    _, labels, stats, _ = cv2.connectedComponentsWithStats(solid)
    biggest = 1 + int(np.argmax(stats[1:, cv2.CC_STAT_AREA]))
    contours, _ = cv2.findContours((labels == biggest).astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    inside = np.zeros_like(solid)
    cv2.drawContours(inside, contours, -1, 1, -1)
    rgba[inside == 0] = 0
    im, path = save(rgba, name)
    im.resize((round(im.width * HEIGHT / im.height), HEIGHT), Image.LANCZOS).save(path, optimize=True)


def panel(sheet, box, blank=()):
    """A drawing from the dossier, whole, without its labels (1500-wide coordinates).

    Whole strokes are picked, never sliced: the big ones centred in the box, and the small
    ones (sparkles, the twins' details) that lie inside it and are not a label.
    """
    k = sheet.shape[1] / 1500
    solid = cv2.dilate((sheet[..., 3] > 25).astype(np.uint8), np.ones((3, 3), np.uint8))
    n, labels, stats, centres = cv2.connectedComponentsWithStats(solid)
    x0, y0, x1, y1 = (v * k for v in box)
    keep = []
    for i in range(1, n):
        x, y, w, h, area = stats[i]
        cx, cy = x + w / 2, y + h / 2
        if not (x0 <= cx < x1 and y0 <= cy < y1):
            continue
        inside = x >= x0 and y >= y0 and x + w <= x1 and y + h <= y1
        label = any(a * k <= cx < c * k and b * k <= cy < d * k for a, b, c, d in blank)
        if max(w, h) > 120 * k / 1.8 or (inside and not label):
            keep.append(i)
    out = sheet.copy()
    out[~np.isin(labels, keep)] = 0
    ys, xs = np.nonzero(out[..., 3] > 25)
    return out[ys.min():ys.max() + 1, xs.min():xs.max() + 1]


def square(rgba, size):
    im, _ = save(rgba, "")
    side = max(im.size)
    out = Image.new("RGBA", (side, side))
    out.paste(im, ((side - im.width) // 2, (side - im.height) // 2))
    return out.resize((size, size), Image.LANCZOS)


BUSTS = {
    "magic": ((32, 24, 262, 286), [(10, 24, 86, 53), (232, 40, 262, 72), (32, 85, 49, 146)]),
    "transform": ((328, 24, 575, 286), [(310, 24, 386, 53)]),
    "guard": ((640, 22, 872, 286), [(610, 24, 686, 53), (826, 55, 872, 80), (855, 98, 872, 120), (620, 222, 668, 248)]),
    "doze-guard": ((936, 22, 1168, 286), [(910, 24, 982, 53), (1110, 52, 1168, 76), (934, 236, 970, 250), (1134, 95, 1168, 162)]),
    "plumber": ((1232, 22, 1458, 286), [(1210, 24, 1282, 53), (1446, 70, 1458, 150)]),
    "doze-plumber": ((62, 300, 266, 567), [(10, 298, 76, 328), (230, 410, 266, 432), (36, 355, 64, 432)]),
    "twins": ((328, 322, 574, 567), [(310, 300, 390, 328), (512, 310, 574, 338)]),
    "doze-twins": ((628, 334, 872, 567), []),
    "reader": ((962, 300, 1140, 567), [(1118, 322, 1140, 348), (960, 298, 982, 327)]),
    "doze-reader": ((1250, 318, 1436, 567), [(1218, 440, 1263, 515), (1429, 322, 1436, 395), (1426, 472, 1436, 510), (1250, 398, 1258, 418), (1210, 298, 1275, 330)]),
}
# Face: row on the sheet and place in the row.
FACES = {"open": (0, 1), "happy": (0, 4), "smile": (0, 6), "wink": (0, 7),
         "teary": (1, 1), "smirk": (1, 4), "tears": (1, 5), "sparkle": (1, 6)}


def face(dossier, row, place):
    x = 277 + 157 * place
    y = (582, 711)[row]
    return panel(dossier, (x - 73, y, x + 73, y + 105))


def disc(im, size, fill, ring=None):
    """A face, as drawn, on a round badge."""
    big = size * 4
    yy, xx = np.mgrid[0:big, 0:big]
    r = np.hypot(xx - big / 2 + 0.5, yy - big / 2 + 0.5)
    out = np.zeros((big, big, 4), np.uint8)
    out[r <= big / 2] = (*fill, 255)
    if ring:
        out[(r <= big / 2) & (r > big * 0.45)] = (*ring, 255)
    base = Image.fromarray(out)
    art = im.resize((round(big * 0.82),) * 2, Image.LANCZOS)
    base.alpha_composite(art, ((big - art.width) // 2, (big - art.height) // 2 + big // 40))
    return base.resize((size, size), Image.LANCZOS)


def small(source, out, size):
    im = Image.open(ART / f"{source}.png").convert("RGBA")
    k = size / max(im.size)
    im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS).save(ART / f"{out}.png", optimize=True)


def main():
    sheet = np.array(Image.open(ASSETS / "source" / "full_body.png").convert("RGBA"))
    for name, box in POSES.items():
        cut(sheet, name, box)
    dossier = np.array(Image.open(ASSETS / "source" / "dossier.png").convert("RGBA"))
    for name, (box, blank) in BUSTS.items():
        im, path = save(panel(dossier, box, blank), name)
        im.save(path, optimize=True)
    for name, at in FACES.items():
        square(face(dossier, *at), 168).save(ART / f"{name}-disc.png", optimize=True)
    # Small copies, averaged down here so no line of a face gets skipped on screen.
    for name in ["guard", "plumber", "reader", "twins"]:
        for src in [name, f"doze-{name}"]:
            small(src, f"thumb-{src}", 112)
        small(name, f"side-{name}", 270)
    for name in ["happy", "open", "smile", "smirk", "sparkle", "tears", "teary", "wink"]:
        small(f"{name}-disc", f"face-{name}", 84)
    icons()


def mark(name):
    """A logo as drawn, only cropped to the drawing and squared."""
    im = Image.open(ASSETS / "source" / f"{name}.png").convert("RGBA")
    im = im.crop(im.getchannel("A").point(lambda v: 255 if v > 25 else 0).getbbox())
    side = max(im.size)
    out = Image.new("RGBA", (side, side))
    out.paste(im, ((side - im.width) // 2, (side - im.height) // 2))
    return out


def tile(art, inner):
    """The logo on a near-black tile, so it shows on any taskbar."""
    out = Image.new("RGBA", (1024, 1024))
    ImageDraw.Draw(out).rounded_rectangle((0, 0, 1023, 1023), 180, fill=(14, 14, 14, 255))
    out.alpha_composite(art.resize((inner, inner), Image.LANCZOS), ((1024 - inner) // 2,) * 2)
    return out


def icons():
    """The simple logo wherever it is small, the detailed one where its lines can be seen."""
    large, small = tile(mark("logo"), 940), tile(mark("logo_small"), 860)
    # The window's sidebar and the tray, which colours a tile behind the shape.
    (ASSETS / "mascot.rgba").write_bytes(mark("logo_small").resize((80, 80), Image.LANCZOS).tobytes())
    tray = Image.new("RGBA", (64, 64))
    tray.paste(mark("logo_small").resize((56, 56), Image.LANCZOS), (4, 4))
    (ASSETS / "tray.alpha").write_bytes(tray.getchannel("A").tobytes())
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [(small if n <= 48 else large).resize((n, n), Image.LANCZOS) for n in sizes]
    frames[-1].save(ASSETS / "app.ico", sizes=[(n, n) for n in sizes], append_images=frames[:-1])
    frames[-1].save(ASSETS / "logo.png", optimize=True)
    large.resize((128, 128), Image.LANCZOS).save(ASSETS.parent / "linux" / "mininord.png", optimize=True)


if __name__ == "__main__":
    main()
