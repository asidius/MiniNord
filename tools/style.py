#!/usr/bin/env python3
"""Build a style's art from its two sheets, both already on a clear background:
parts_source.webp (one face, 17 expressions) and squad_source.webp.

Writes assets/<style>/: the four story poses, the face parts and patches the app
lays over them (same names and coordinates as assets/mini), the bubble faces,
her squad and the app icon. Needs Pillow, numpy and opencv.
Run from the repo root: python3 tools/style.py vinyl|gruvbox
(Gruvbox's sheets come from tools/gruvbox_sheets.py.)
"""
import sys
from pathlib import Path
import cv2
import numpy as np
from PIL import Image

ASSETS = Path(__file__).resolve().parent.parent / "assets"
STYLE = sys.argv[1]
GRUVBOX = STYLE == "gruvbox"
OUT = ASSETS / STYLE
for d in ("mini", "story"):
    (OUT / d).mkdir(exist_ok=True)
# As in assets/mini/make_parts.py: shared face coordinates and each pose's anchor.
BOX = (100, 100, 220, 170)
CANON = (209.5, 178)
POSE = {"secured": (209.9, 201, 1.2), "worried": (209.8, 194, 1.22),
        "sad": (209.8, 195, 1.22), "transform": (209.9, 201, 1.2)}
PATCH = (100, 130, 220, 160)
# The connecting pose is its own drawing, so it has its own anchor. main.slint
# holds the same numbers, printed at the end of a run.

SHEET = np.array(Image.open(OUT / "parts_source.webp").convert("RGBA"))
if GRUVBOX:
    K = 79 / 88             # her eyes are 79 px apart, Vinyl's 88 at K = 1
    W, H = 380, 362
    EYES = (189, 169)       # between the eyes, inside a cell
    SCALE = 1.1             # sheet pixels per shared face pixel
    CELL_X, CELL_Y = [390 * i for i in range(6)], [370 * i for i in range(3)]
else:
    K = SHEET.shape[1] / 2576   # the measurements below are for a 2576 px sheet
    W, H = round(380 * K), round(381 * K)
    EYES = (round(192 * K), round(180 * K))
    SCALE = 1.148 * K
    CELL_X = [round(x * K) for x in (43, 465, 887, 1310, 1731, 2153)]
    CELL_Y = [round(y * K) for y in (44, 516, 988)]
PAD = 30


def cell_rgba(n):
    col, row = (n - 1) % 6, (n - 1) // 6
    x, y = CELL_X[col], CELL_Y[row]
    c = SHEET[y:y + H, x:x + W].copy()
    # Drop the sheet's blue frame lines: she is all warm tones, the frame is not.
    if GRUVBOX:
        return cv2.copyMakeBorder(c, PAD, PAD, PAD, PAD, cv2.BORDER_CONSTANT, value=(0, 0, 0, 0))
    edge = np.ones(c.shape[:2], bool)
    edge[9:-9, 9:-9] = False
    c[edge & (c[..., 2].astype(int) - c[..., 0] > 6)] = 0
    c[:8] = 0
    c[-3:] = 0
    return cv2.copyMakeBorder(c, PAD, PAD, PAD, PAD, cv2.BORDER_CONSTANT, value=(0, 0, 0, 0))


def on_white(c):
    a = c[..., 3:].astype(np.float32) / 255
    return (c[..., :3] * a + 255 * (1 - a)).astype(np.uint8)


BASE_RGBA = cell_rgba(1)
BASE = on_white(BASE_RGBA)
EX, EY = EYES[0] + PAD, EYES[1] + PAD


def aligned_rgba(n):
    """Cell n shifted onto the blank cell, matched on the top of the head."""
    c = cell_rgba(n)
    hit = cv2.matchTemplate(on_white(c), BASE[PAD + 20:PAD + 115, PAD + 95:PAD + 300], cv2.TM_SQDIFF)
    _, _, (x, y), _ = cv2.minMaxLoc(hit)
    m = np.float32([[1, 0, PAD + 95 - x], [0, 1, PAD + 20 - y]])
    return cv2.warpAffine(c, m, c.shape[1::-1], flags=cv2.INTER_NEAREST, borderValue=(0, 0, 0, 0))


def aligned(n):
    return on_white(aligned_rgba(n))


def box(dx0, dy0, dx1, dy1):
    """A region of a cell, measured from between the eyes."""
    m = np.zeros(BASE.shape[:2], bool)
    m[int(EY + dy0 * K):int(EY + dy1 * K), int(EX + dx0 * K):int(EX + dx1 * K)] = True
    return m


# The blank face: the patch of skin around a point below the eyes.
seed = BASE[EY + 30, EX].astype(int)
skin = (np.abs(BASE.astype(int) - seed).max(2) < 34).astype(np.uint8)
_, labels = cv2.connectedComponents(skin, connectivity=4)
FACE = cv2.dilate((labels == labels[EY + 30, EX]).astype(np.uint8), np.ones((5, 5), np.uint8)) > 0


def resample(rgba, m, size):
    """Warp with soft edges and no dark or pale fringe from clear pixels."""
    a = rgba[..., 3].astype(np.float32) / 255
    pre = cv2.warpAffine(rgba[..., :3].astype(np.float32) * a[..., None], m, size, flags=cv2.INTER_LINEAR)
    a = cv2.warpAffine(a, m, size, flags=cv2.INTER_LINEAR)
    rgb = pre / np.maximum(a, 1e-3)[..., None]
    return np.dstack([np.clip(rgb, 0, 255), np.clip(a * 255, 0, 255)]).astype(np.uint8)


def framed(rgba, pose):
    """A cell placed in the pose's 420x420 frame, eyes where the app expects them."""
    ax, ay, grow = POSE[pose]
    k = grow / SCALE
    return resample(rgba, np.float32([[k, 0, ax - EX * k], [0, k, ay - EY * k]]), (420, 420))


def to_parts(img, mask):
    k = 1 / SCALE
    m = np.float32([[k, 0, CANON[0] - EX * k - BOX[0]], [0, k, CANON[1] - EY * k - BOX[1]]])
    alpha = mask.astype(np.float32)
    pre = cv2.warpAffine(img.astype(np.float32) * alpha[..., None], m, BOX[2:], flags=cv2.INTER_LINEAR)
    alpha = cv2.warpAffine(alpha, m, BOX[2:], flags=cv2.INTER_LINEAR)
    rgb = pre / np.maximum(alpha, 1e-3)[..., None]
    return np.dstack([np.clip(rgb, 0, 255), np.where(alpha >= 0.45, 255, 0)]).astype(np.uint8)


def changed(c, region, lo, smallest):
    mask = (np.abs(c.astype(int) - BASE.astype(int)).max(2) > lo) & region
    _, lab, stats, _ = cv2.connectedComponentsWithStats(mask.astype(np.uint8), connectivity=8)
    return mask & (stats[lab, cv2.CC_STAT_AREA] >= smallest)


def feature(n, region, lo=40, inside=True, smallest=24):
    c = aligned(n)
    return to_parts(c, changed(c, region & FACE if inside else region, lo, smallest))


def save(path, a):
    Image.fromarray(a).save(OUT / path, optimize=True)


eye_box = box(-76, -30, -10, 26) | box(10, -30, 76, 26)
mouth_box = box(-30, 30, 30, 70)
eyes_open = feature(2, eye_box, smallest=60)
PARTS = {f"eyes_{name}": feature(n, eye_box, smallest=40) for n, name in
         [(3, "half"), (4, "closed"), (5, "happy"), (6, "wink"), (7, "squeeze"), (8, "teary")]}
PARTS |= {f"mouth_{name}": feature(n, mouth_box) for n, name in
          [(9, "smile"), (10, "small"), (11, "wide"), (12, "wavy"), (13, "pout")]}
PARTS["mouth_cry"] = feature(16, mouth_box)
PARTS["mouth_art_smile"] = PARTS["mouth_smile"]
PARTS["mouth_art_small"] = PARTS["mouth_small"]
PARTS["fx_blush"] = feature(14, box(-75, 16, 75, 40), lo=18)


def differs(n, ref, region, smallest=6):
    """Where cell n differs from cell ref."""
    mask = (np.abs(aligned(n).astype(int) - aligned(ref).astype(int)).max(2) > 40) & region
    _, lab, stats, _ = cv2.connectedComponentsWithStats(mask.astype(np.uint8), connectivity=8)
    return mask & (stats[lab, cv2.CC_STAT_AREA] >= smallest)


def watery(n):
    hsv = cv2.cvtColor(aligned(n), cv2.COLOR_RGB2HSV)
    return (hsv[..., 0] > 80) & (hsv[..., 0] < 130) | ((hsv[..., 1] < 40) & (hsv[..., 2] > 225))


sweat_box = box(40, -75, 100, -5)
tear_box = box(-72, 8, -18, 80) | box(18, 8, 72, 80)
if GRUVBOX:
    # All one tone, so tears and sweat are what a cell has that its twin hasn't.
    sweat = differs(15, 9, sweat_box, 20)
    tears = differs(16, 2, box(-72, 20, -18, 80) | box(18, 20, 72, 80), 20)
else:
    sweat = differs(15, 1, sweat_box) & watery(15)
    tears = differs(16, 1, tear_box) & watery(16)
PARTS["fx_tears"] = to_parts(aligned(16), tears)
PARTS["fx_sweat"] = to_parts(aligned(15), sweat)
sparkle = np.array(Image.open(ASSETS / "mini/fx_sparkles.png").convert("RGBA"))
tone = cv2.cvtColor(sparkle[..., :3], cv2.COLOR_RGB2GRAY).astype(float)
PARTS["fx_sparkles"] = np.dstack([np.interp(tone, [0, 140, 210, 255], stops) for stops in
                                  (((184, 250, 251, 255), (120, 189, 241, 250), (20, 47, 199, 230)) if GRUVBOX
                                   else ((120, 217, 242, 255), (70, 150, 204, 250), (20, 60, 110, 230)))]
                                 + [sparkle[..., 3]]).astype(np.uint8)

# The iris is split off the open eyes so it can follow the cursor.
if GRUVBOX:
    yy, xx = np.mgrid[:BASE.shape[0], :BASE.shape[1]]
    discs = np.zeros(BASE.shape[:2], bool)
    for ix in (148, 230):
        discs |= ((xx - PAD - ix) / 13.0) ** 2 + ((yy - PAD - 171) / 16.5) ** 2 <= 1
    iris_at = (to_parts(aligned(2), discs)[..., 3] > 0) & (eyes_open[..., 3] > 0)
else:
    hsv = cv2.cvtColor(eyes_open[..., :3], cv2.COLOR_RGB2HSV)
    amber = (eyes_open[..., 3] > 0) & (hsv[..., 0] > 10) & (hsv[..., 0] < 35) & (hsv[..., 1] > 170) & (hsv[..., 2] > 180)
    yy, xx = np.mgrid[:BOX[3], :BOX[2]]
    iris_at = np.zeros(amber.shape, bool)
    for side in (xx < 110, xx >= 110):
        ys, xs = np.nonzero(amber & side)
        iris_at |= (((xx - np.median(xs)) / 14.5) ** 2 + ((yy - np.median(ys) + 9) / 19.0) ** 2) <= 1
    iris_at &= eyes_open[..., 3] > 0
iris = eyes_open.copy()
iris[~iris_at, 3] = 0
white = eyes_open.copy()
white[iris_at, :3] = (235, 219, 178) if GRUVBOX else (246, 236, 224)
PARTS["eyes_white"], PARTS["eyes_iris"] = white, iris
for name, a in PARTS.items():
    save(f"mini/{name}.png", a)

# --- the four poses: whole cells from the sheet --------------------------------
def pose_art(n, extra=None):
    img = aligned_rgba(n)
    if extra:
        c = aligned_rgba(extra[0])
        m = cv2.morphologyEx(extra[1].astype(np.uint8), cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8)) > 0
        m &= c[..., 3] > 0
        img[m] = c[m]
    return img


CELLS = {
    "secured": pose_art(6),
    "worried": pose_art(7, (15, sweat)),
    "sad": pose_art(16),
}
blank = {}
for pose, img in CELLS.items():
    art = framed(img, pose)
    save(f"story/{pose}.png", art)
    empty = blank[pose] = framed(BASE_RGBA, pose)
    ax, ay, grow = POSE[pose]
    k = grow * K / SCALE

    def region(dx0, dy0, dx1, dy1):
        m = np.zeros((420, 420), bool)
        m[int(ay + dy0 * k):int(ay + dy1 * k), int(ax + dx0 * k):int(ax + dx1 * k)] = True
        return m

    for part, where in (("eyes", region(-76, -32, 76, 28) | region(-74, 8, -20, 85) | region(20, 8, 74, 85)),
                        ("mouth", region(-30, 28, 30, 78))):
        diff = (np.abs(art[..., :3].astype(int) - empty[..., :3].astype(int)).max(2) > 9) & where
        diff = cv2.dilate(diff.astype(np.uint8), np.ones((5, 5), np.uint8)) > 0
        out = empty.copy()
        out[..., 3] = np.where(diff, out[..., 3], 0)
        x, y, w, h = PATCH
        save(f"mini/patch_{part}_{pose}.png", out[y:y + h, x:x + w])

# --- the squad, each drawing as supplied --------------------------------------
SQUAD = np.array(Image.open(OUT / "squad_source.webp").convert("RGBA"))
ROWS = [(230, 760), (960, 1486)]
COLS = [[0, 452, 925, 1390, 1850, 2304], [0, 452, 920, 1390, 1850, 2304]]
NAMES = [["magical", "transform", "bouncer", "bouncer_zz", "plumber"],
         ["plumber_zz", "twins", "twins_zz", "translator", "translator_zz"]]


def squad(name):
    row = next(i for i, names in enumerate(NAMES) if name in names)
    col = NAMES[row].index(name)
    k = 1 if GRUVBOX else SQUAD.shape[1] / 2304
    if GRUVBOX:
        (y0, y1), (x0, x1) = (row * 530, row * 530 + 516), (col * 460, col * 460 + 437)
    else:
        (y0, y1), (x0, x1) = ROWS[row], COLS[row][col:col + 2]
    c = SQUAD[int(y0 * k):int(y1 * k), int(x0 * k):int(x1 * k)]
    ys, xs = np.nonzero(c[..., 3] > 24)
    return c[ys.min():ys.max() + 1, xs.min():xs.max() + 1]


def squared(c, size):
    """Bottom-aligned and centred on a clear square, as the app's cards expect."""
    h, w = c.shape[:2]
    k = size / max(h, w)
    small = Image.fromarray(c).convert("RGBa").resize((round(w * k), round(h * k)), Image.LANCZOS).convert("RGBA")
    out = Image.new("RGBA", (size, size))
    out.alpha_composite(small, ((size - small.width) // 2, size - small.height))
    return np.array(out)


for name in (n for row in NAMES for n in row):
    c = squad(name)
    if name not in ("magical", "transform"):
        save(f"story/{name}.png", squared(c, 224))

# --- connecting: the transforming drawing --------------------------------------
art = squared(squad("transform"), 420)
save("story/transform.png", art)
# Skin painted over its shut eyes and smile, for when she pulls another face.
th, tw = squad("transform").shape[:2]
tk = 420 / max(th, tw)
left, top = (420 - tw * tk) / 2, 420 - th * tk
if GRUVBOX:
    # The eye line and mouth of her transforming panel, from the drawing's corner.
    ys, xs = np.nonzero(SQUAD[0:511, 460:897, 3] > 24)
    ox, oy = xs.min(), ys.min()
    between, sep = (223 - 6 - ox, 242 - 6 - oy), 92
    EYE_HOLES = [(x - ox - 6, 232 - oy - 6, x - ox + 40 - 6, 255 - oy - 6) for x in (156, 248)]
    MOUTH_HOLE = [(204 - ox - 6, 283 - oy - 6, 242 - ox - 6, 299 - oy - 6)]
    TRANSFORM = (left + between[0] * tk, top + between[1] * tk, sep * tk / (79 / SCALE))
else:
    EYE_HOLES = [(143, 190, 196, 216), (234, 190, 290, 216)]
    MOUTH_HOLE = [(194, 241, 238, 258)]
    TRANSFORM = (208.2, 177.2, 1.06)
print("TRANSFORM", [round(float(v), 2) for v in TRANSFORM])
for part, rects in (("eyes", EYE_HOLES), ("mouth", MOUTH_HOLE)):
    hole = np.zeros((420, 420), np.uint8)
    for x0, y0, x1, y1 in rects:
        cv2.rectangle(hole, (int(left + x0 * tk), int(top + y0 * tk)), (int(left + x1 * tk), int(top + y1 * tk)), 255, -1)
    out = art.copy()
    out[..., :3] = cv2.inpaint(art[..., :3], hole, 5, cv2.INPAINT_TELEA)
    out[..., 3] = np.where(hole > 0, art[..., 3], 0)
    x, y, w, h = PATCH
    save(f"mini/patch_{part}_transform.png", out[y:y + h, x:x + w])

# --- the little faces in bubbles, the header and the bar -------------------------
for pose, name in (("secured", "mascot"), ("worried", "mascot_worried"), ("sad", "mascot_sad")):
    face = Image.fromarray(framed(CELLS[pose], "secured")).convert("RGBa").crop((60, 20, 360, 320))
    face = face.resize((80, 80), Image.BOX).convert("RGBA")
    face.putalpha(face.getchannel("A").point(lambda a: 255 if a >= 128 else 0))
    (OUT / f"{name}.rgba").write_bytes(face.tobytes())

# --- the app icon: her head and paws, framed like linux/mininord.png -----------
art = Image.open(OUT / "story/secured.png").convert("RGBA")
art = art.crop(art.getbbox())
side = max(art.size)
icon = Image.new("RGBA", (side, side))
icon.alpha_composite(art, ((side - art.width) // 2, side - art.height))
icon.resize((256, 256), Image.LANCZOS).save(OUT / "icon.png", optimize=True)

# --- a picture of everything, to check by eye ------------------------------------
def place(part, pose):
    ax, ay, grow = POSE[pose]
    m = np.float32([[grow, 0, ax + (BOX[0] - CANON[0]) * grow], [0, grow, ay + (BOX[1] - CANON[1]) * grow]])
    return Image.fromarray(cv2.warpAffine(np.ascontiguousarray(part), m, (420, 420), flags=cv2.INTER_NEAREST))


SHOTS = [[], ["eyes_white", "eyes_iris", "mouth_smile"]]
SHOTS += [[f"eyes_{n}", "mouth_small"] for n in ("half", "closed", "happy", "wink", "squeeze", "teary")]
SHOTS += [["eyes_white", "eyes_iris", f"mouth_{n}"] for n in ("small", "wide", "wavy", "pout")]
SHOTS += [["eyes_white", "eyes_iris", "mouth_small", f"fx_{n}"] for n in ("blush", "sweat", "tears", "sparkles")]
sheet = Image.new("RGBA", (6 * 420, 4 * 420), (20, 20, 19, 255))
for i, names in enumerate(SHOTS):
    c = Image.fromarray(blank["secured"])
    for n in names:
        c.alpha_composite(place(PARTS[n], "secured"))
    sheet.alpha_composite(c, ((i % 6) * 420, (i // 6) * 420))
# Bottom row: each pose as drawn, then with another face put on it.
for i, pose in enumerate(POSE):
    art = Image.open(OUT / f"story/{pose}.png")
    sheet.alpha_composite(art, (i * 420, 3 * 420))
for i, pose in enumerate(("sad", "worried")):
    c = Image.open(OUT / f"story/{pose}.png").convert("RGBA")
    for part in ("eyes", "mouth"):
        c.alpha_composite(Image.open(OUT / f"mini/patch_{part}_{pose}.png"), PATCH[:2])
    for n in ("eyes_happy", "mouth_smile"):
        c.alpha_composite(place(PARTS[n], pose))
    sheet.alpha_composite(c, ((4 + i) * 420, 3 * 420))
sheet.convert("RGB").resize((1680, 1120), Image.LANCZOS).save(f"/tmp/g/check-{STYLE}.png")
