#!/usr/bin/env python3
"""The worn record textures for a style in the app and the Omarchy sprite, and
that style's copy of the sprite's art and colours.

Needs Pillow, numpy and opencv. Run after tools/style.py and tools/worn.py, from the repo root:
python3 tools/style_sprite.py vinyl|gruvbox
"""
import shutil
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
STYLE = sys.argv[1]
GRUVBOX = STYLE == "gruvbox"
ART = ROOT / "assets" / STYLE
rng = np.random.default_rng(33)

CREAM = (235, 219, 178) if GRUVBOX else (211, 202, 191)
BLACK = (29, 32, 33) if GRUVBOX else (6, 6, 6)
# The record's paper label and its ring.
LABEL, RIM, RING = (((215, 153, 33), (124, 111, 100), (124, 111, 100)) if GRUVBOX
                    else ((190, 180, 164), (98, 90, 77), (120, 110, 95)))


def noise(w, h, grid):
    small = rng.random((h // grid + 2, w // grid + 2)).astype(np.float32)
    return cv2.resize(small, (w, h), interpolation=cv2.INTER_CUBIC)


def over(base, rgb, alpha):
    """Blend a flat colour into a float image through an alpha mask."""
    a = np.clip(alpha, 0, 1)[..., None]
    base += (np.float32(rgb) - base) * a


def record(size, label=None, wear=1.0):
    """A played record, `size` square, as RGBA. `label` is art for the middle."""
    s = size * 2
    c = s / 2
    y, x = np.mgrid[:s, :s].astype(np.float32)
    d = np.hypot(x - c, y - c) / c
    ang = np.arctan2(y - c, x - c)
    groove = np.sin(d * size * 0.55) * 0.5 + 0.5
    sheen = np.clip(np.cos(2 * (ang + 0.8)), 0, 1) ** 5
    tone = 13 + 7 * groove + 34 * sheen * (0.35 + 0.65 * groove)
    img = np.dstack([tone, tone * 0.98, tone * 0.95]).astype(np.float32)
    # Gaps between the tracks, and the rim.
    for r in (0.52, 0.68, 0.83):
        over(img, (7, 7, 7), (np.abs(d - r) < 0.006) * 0.9)
    over(img, (74, 70, 63), (np.abs(d - 0.985) < 0.008) * 1.0)
    # Scuffs: short bright arcs left by years of handling.
    for _ in range(int(46 * wear)):
        r, a, length = rng.uniform(0.4, 0.96), rng.uniform(-np.pi, np.pi), rng.uniform(0.05, 0.6)
        arc = (np.abs(d - r) < 0.0022) & (np.abs(np.angle(np.exp(1j * (ang - a)))) < length / 2)
        over(img, CREAM, arc * rng.uniform(0.08, 0.3))
    out = Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).convert("RGBA")
    mask = Image.fromarray((np.clip((1 - d) * c, 0, 1) * 255).astype(np.uint8))
    out.putalpha(mask)
    pen = ImageDraw.Draw(out)
    lr = s * 0.17
    if label is None:
        pen.ellipse((c - lr, c - lr, c + lr, c + lr), fill=(*LABEL, 255), outline=(*RIM, 255), width=max(2, s // 200))
        pen.ellipse((c - lr * 0.62, c - lr * 0.62, c + lr * 0.62, c + lr * 0.62), outline=(*RING, 255), width=max(1, s // 300))
        pen.ellipse((c - lr * 0.09, c - lr * 0.09, c + lr * 0.09, c + lr * 0.09), fill=(*BLACK, 255))
    return out.resize((size, size), Image.LANCZOS)


def sleeve(w, h, ring=None, strength=1.0):
    """A black record sleeve: card grain, mottling, scratches and ring wear."""
    img = np.full((h, w, 3), BLACK, np.float32) + 3
    img += ((noise(w, h, max(w // 12, 1)) - 0.5) * 7 * strength)[..., None]
    img += ((rng.random((h, w)).astype(np.float32) - 0.5) * 9 * strength)[..., None]
    if ring:
        cx, cy, r = ring
        y, x = np.mgrid[:h, :w].astype(np.float32)
        off = np.hypot(x - cx, y - cy) - r
        patchy = np.clip(noise(w, h, max(int(r) // 7, 1)) * 1.7 - 0.45, 0, 1) * (0.55 + 0.45 * noise(w, h, 3))
        over(img, CREAM, np.exp(-(off / (r * 0.022)) ** 2) * patchy * 0.30 * strength)
        over(img, CREAM, np.exp(-(off / (r * 0.11)) ** 2) * patchy * 0.07 * strength)
    scratches = np.zeros((h, w), np.uint8)
    for _ in range(int(w * h / 38000)):
        px, py, a = rng.uniform(0, w), rng.uniform(0, h), rng.uniform(-0.5, 0.5) + rng.choice([0, 1.3])
        n = rng.uniform(8, w / 18)
        cv2.line(scratches, (int(px), int(py)), (int(px + n * np.cos(a)), int(py + n * np.sin(a))),
                 int(rng.uniform(40, 150)), 1, cv2.LINE_AA)
    over(img, CREAM, scratches / 255 * 0.35 * strength)
    return Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).convert("RGBA")


TONES = {
    "4687ff": "ebdbb2", "05070b": "161819", "090c13": "1d2021", "0e1320": "282828", "182135": "3c3836",
    "0d1a33": "3c3836", "c8d3ee": "ebdbb2", "6b7899": "a89984", "ebf2fe": "fbf1c7",
} if GRUVBOX else {
    "4687ff": "d3cabf", "05070b": "060606", "090c13": "0b0b0b", "0e1320": "121211", "182135": "2c2a26",
    "0d1a33": "23221f", "c8d3ee": "e0d8cd", "6b7899": "9a948a", "ebf2fe": "f2ece2",
}


def retone(text):
    for old, new in TONES.items():
        text = text.replace(old, new)
    return text


def plugin_files():
    chat = ROOT / "omarchy" / STYLE
    (chat / "art").mkdir(parents=True, exist_ok=True)
    for theirs, ours in (("happy", "secured"), ("magic", "transform"), ("sad", "sad"), ("worried", "worried")):
        shutil.copyfile(ART / f"story/{ours}.png", chat / f"art/{theirs}.png")

    qml = retone((ROOT / "omarchy/plugin/Theme.qml").read_text())
    qml = qml.replace("#e0a84a", "#d79921" if GRUVBOX else "#d0ab70").replace('wear: ""', 'wear: Qt.resolvedUrl("wear.png")') \
             .replace('record: ""', 'record: Qt.resolvedUrl("record.png")') \
             .replace('card: ""', 'card: Qt.resolvedUrl("card.png")').replace("radius: 0", "radius: 6")
    shutil.copyfile(ART / "card.png", chat / "card.png")
    (chat / "Theme.qml").write_text(qml)

    # Worn card for the panels, and a record to stand in front of.
    wear = sleeve(512, 512, (300, 190, 190), 0.9)
    wear.putalpha(120)
    wear.save(chat / "wear.png", optimize=True)
    record(360).save(chat / "record.png", optimize=True)


plugin_files()
record(420).save(ART / "record.png", optimize=True)
