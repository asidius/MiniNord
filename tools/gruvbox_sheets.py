#!/usr/bin/env python3
"""Cut the drawings out of the two Gruvbox sheets (both already on a clear
background) and tone them to the Gruvbox dark palette, ready for tools/style.py.

python3 tools/gruvbox_sheets.py <expression sheet> <squad sheet>
"""
import sys
from pathlib import Path
import cv2
import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "assets/gruvbox"
DARK, CREAM, ORANGE = np.array((29, 32, 33.)), np.array((235, 219, 178.)), np.array((214, 93, 14.))


def load(path):
    """The sheet at 2576x1449, the size the measurements below are for."""
    im = Image.open(path).convert("RGBa").resize((2576, 1449), Image.LANCZOS)
    return np.array(im.convert("RGBA"))


def cut(rgba):
    """A panel's drawing, toned, without what is left of its frame line."""
    rgb, alpha = rgba[..., :3].copy(), rgba[..., 3].copy()
    lum = cv2.cvtColor(rgb, cv2.COLOR_RGB2GRAY).astype(np.float32)
    t = np.clip((lum - 22) / (232 - 22), 0, 1)[..., None]
    out = DARK + (CREAM - DARK) * t
    red = rgb[..., 0].astype(int) - rgb[..., 1]
    blush = (np.clip((red - 14) / 30, 0, 1) * (lum > 120))[..., None]
    out = out * (1 - blush) + ORANGE * blush
    alpha[:5] = alpha[:, :4] = alpha[:, -4:] = 0
    return np.dstack([out.round().astype(np.uint8), alpha])


parts, squad = (load(p) for p in sys.argv[1:3])

# 17 expressions, 6 to a row, into 380x362 cells.
sheet = np.zeros((3 * 370, 6 * 390, 4), np.uint8)
for n in range(17):
    col, row = n % 6, n // 6
    x, y = [40, 462, 884, 1306, 1729, 2151][col] + 5, [145, 576, 1008][row] + 4
    c = cut(parts[y:y + 348, x:x + 374])
    # The bottom rows are repeated so the jacket reaches the floor of the frame.
    c = np.vstack([c, np.repeat(c[-1:], 14, axis=0)])
    sheet[row * 370:row * 370 + 362, col * 390 + 3:col * 390 + 377] = c
Image.fromarray(sheet).save(OUT / "parts_source.webp", lossless=True)

sheet = np.zeros((2 * 530, 5 * 460, 4), np.uint8)
for row, top in enumerate((115, 763)):
    for col, left in enumerate((66, 566, 1064, 1563, 2061)):
        c = cut(squad[top + 6:top + 517, left + 6:left + 443])
        sheet[row * 530:row * 530 + c.shape[0], col * 460:col * 460 + c.shape[1]] = c
Image.fromarray(sheet).save(OUT / "squad_source.webp", lossless=True)
