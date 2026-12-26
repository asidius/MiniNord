#!/usr/bin/env python3
"""Everything around the Vinyl art: the worn record textures the app and the
Omarchy theme use, and the theme's own colours, wallpapers and plugin files.

Needs Pillow, numpy and opencv. Run after tools/vinyl.py, from the repo root:
python3 tools/vinyl_theme.py
"""
import shutil
from pathlib import Path
import cv2
import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ART = ROOT / "assets/vinyl"
BASE = ROOT / "omarchy-theme"
THEME = BASE / "vinyl"
FULL = BASE / "full/vinyl"
rng = np.random.default_rng(33)

CREAM = (211, 202, 191)
BLACK = (6, 6, 6)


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
        pen.ellipse((c - lr, c - lr, c + lr, c + lr), fill=(190, 180, 164, 255), outline=(98, 90, 77, 255), width=max(2, s // 200))
        pen.ellipse((c - lr * 0.62, c - lr * 0.62, c + lr * 0.62, c + lr * 0.62), outline=(120, 110, 95, 255), width=max(1, s // 300))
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


def paste(canvas, art, width, centre, bottom, pixel=True):
    art = art if isinstance(art, Image.Image) else Image.open(art).convert("RGBA")
    k = width / art.width
    art = art.resize((width, round(art.height * k)), Image.NEAREST if pixel else Image.LANCZOS)
    canvas.alpha_composite(art, (centre - width // 2, bottom - art.height))


def spine_text(canvas, x, y, lines):
    """Small sleeve lettering in aged cream."""
    pen = ImageDraw.Draw(canvas)
    font = str(ROOT / "assets/fonts/JetBrainsMono-Bold.ttf")
    from PIL import ImageFont
    for text, size, colour in lines:
        pen.text((x, y), text, font=ImageFont.truetype(font, size), fill=colour)
        y += int(size * 1.45)


def wallpapers():
    out = THEME / "backgrounds"
    out.mkdir(parents=True, exist_ok=True)
    W, H = 3840, 2160
    words = [("MINI", 150, (224, 216, 205, 255)), ("SIDE A   33 1/3 RPM", 46, (154, 148, 138, 255)),
             ("STEREO  ·  SECURED", 46, (154, 148, 138, 255))]

    bg = sleeve(W, H, (2350, 960, 780))
    bg.alpha_composite(record(1500), (1600, 210))
    # Full body, a whole number of screen pixels per art pixel.
    mini = Image.open(ART / "full/mini.png").convert("RGBA")
    k = 8
    bg.alpha_composite(mini.resize((mini.width * k, mini.height * k), Image.NEAREST), (1980 - 55 * k, 1890 - mini.height * k))
    spine_text(bg, 230, 1560, words)
    bg.convert("RGB").save(out / "1-mini.jpg", quality=88)

    bg = sleeve(W, H, (1920, 1030, 820))
    for i, name in enumerate(("bouncer", "plumber", "twins", "translator")):
        cx = 690 + i * 820
        bg.alpha_composite(record(640), (cx - 320, 560))
        art = Image.open(ART / f"big/{name}.png").convert("RGBA")
        k = 620 / art.height
        paste(bg, art, round(art.width * k), cx, 1300, pixel=False)
    spine_text(bg, 230, 1560, [("THE SQUAD", 110, words[0][2]), words[1]])
    bg.convert("RGB").save(out / "2-squad.jpg", quality=88)

    bg = sleeve(W, H, (1920, 1000, 760))
    bg.alpha_composite(record(1420), (1210, 290))
    paste(bg, ART / "big/transform.png", 1000, 1920, 1710, pixel=False)
    bg.convert("RGB").save(out / "3-transform.jpg", quality=88)

    bg = sleeve(W, H, (1920, 1080, 900), 1.15)
    bg.alpha_composite(record(900), (W - 520, H - 520))
    bg.convert("RGB").save(out / "5-pixels.jpg", quality=88)
    Image.open(out / "1-mini.jpg").resize((1280, 720), Image.LANCZOS).save(THEME / "preview.png", optimize=True)


TONES = {
    "4687ff": "d3cabf", "05070b": "060606", "090c13": "0b0b0b", "0e1320": "121211", "182135": "2c2a26",
    "0d1a33": "23221f", "c8d3ee": "e0d8cd", "6b7899": "9a948a", "ebf2fe": "f2ece2",
}


def retone(text):
    for old, new in TONES.items():
        text = text.replace(old, new)
    return text


COLOURS = """mode = "dark"

accent = "#d3cabf"
selection = "#23221f"
muted = "#2c2a26"

splash_accent = "#d3cabf"
splash_foreground = "#e0d8cd"

background = "#060606"
dark_background = "#040404"
darker_background = "#020202"
lighter_background = "#121211"

foreground = "#e0d8cd"
dark_foreground = "#9a948a"
light_foreground = "#e4ddd2"
bright_foreground = "#f2ece2"

red = "#cf6a5f"
yellow = "#d0ab70"
orange = "#c98a55"
green = "#a9bd8e"
cyan = "#9db5ae"
blue = "#b59a7a"
magenta = "#b3a3b8"
brown = "#75493d"

bright_red = "#e58a7f"
bright_yellow = "#f4d09a"
bright_green = "#c4d6a8"
bright_cyan = "#bcd3cc"
bright_blue = "#d9bd9a"
bright_magenta = "#cabacf"
"""


def theme_files():
    THEME.mkdir(parents=True, exist_ok=True)
    (THEME / "colors.toml").write_text(COLOURS)
    for f in [BASE / "hyprland.lua", *BASE.glob("shell.*.toml")]:
        (THEME / f.name).write_text(retone(f.read_text()))


def plugin_files():
    chat = FULL / "plugins/mininord.chat"
    mascot = FULL / "plugins/mininord.mascot"
    ff = FULL / "fastfetch"
    for d in (chat / "art", mascot, ff):
        d.mkdir(parents=True, exist_ok=True)
    for theirs, ours in (("happy", "secured"), ("magic", "transform"), ("sad", "sad"), ("worried", "worried")):
        shutil.copyfile(ART / f"story/{ours}.png", chat / f"art/{theirs}.png")

    qml = retone((BASE / "full/plugins/mininord.chat/Theme.qml").read_text())
    qml = qml.replace("#e0a84a", "#d0ab70").replace('wear: ""', 'wear: Qt.resolvedUrl("wear.png")') \
             .replace('record: ""', 'record: Qt.resolvedUrl("record.png")')
    (chat / "Theme.qml").write_text(qml)

    # Worn card for the panels, and a record to stand in front of.
    wear = sleeve(512, 512, (300, 190, 190), 0.9)
    wear.putalpha(120)
    wear.save(chat / "wear.png", optimize=True)
    record(360).save(chat / "record.png", optimize=True)

    # Her bar button is a single with her face on the label.
    face = Image.open(ART / "story/secured.png").convert("RGBA").crop((60, 20, 360, 320))
    head = record(192, label=True, wear=0.3)
    paste(head, face, 164, 96, 182, pixel=False)
    head.resize((96, 96), Image.LANCZOS).save(mascot / "head.png", optimize=True)

    # The terminal greeting.
    hello = Image.new("RGBA", (560, 520), (0, 0, 0, 0))
    hello.alpha_composite(record(500), (30, 0))
    paste(hello, ART / "story/secured.png", 440, 280, 520)
    hello.save(ff / "mininord.png", optimize=True)
    conf = (BASE / "full/fastfetch/config.jsonc").read_text()
    conf = conf.replace("38;2;107;120;153", "38;2;154;148;138").replace("38;2;45;58;92", "38;2;98;90;77") \
               .replace("{#1;34}M I N I{#}", "{#1;38;2;224;216;205}M I N I   ·   SIDE A{#}")
    (ff / "config.jsonc").write_text(conf)


wallpapers()
theme_files()
plugin_files()
record(420).save(ART / "record.png", optimize=True)
