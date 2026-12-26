#!/usr/bin/env python3
"""Cut Mini's face parts out of the story art. Needs Pillow, numpy and opencv.

Every part is a 220x170 transparent layer in shared face coordinates (box origin
100,100, eyes centred on CANON), so any part drops onto any pose with one
transform. Draws the two cheerful poses from the jacket art in logo.png, then
writes the parts, the patches that hide each pose's own face, and sheet.png.
faces_source.webp is the generated parts sheet the expressions come from.
"""
from pathlib import Path
import cv2
import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
STORY = HERE.parent / "story"
BOX = (100, 100, 220, 170)  # x, y, width, height
# The point between the eyes in the shared face coordinates.
CANON = (209.5, 178)
# Per pose: the point between the eyes, and its size against those coordinates.
POSE = {"secured": (209.9, 201, 1.2), "worried": (209.8, 194, 1.22),
        "sad": (209.8, 195, 1.22), "transform": (209.9, 201, 1.2)}

# Secured: her jacket art, a touch smaller so the ears clear the frame.
jacket = Image.open(HERE.parent / "logo.png").convert("RGBA").resize((395, 395), Image.LANCZOS)
canvas = Image.new("RGBA", (420, 420))
canvas.alpha_composite(jacket, (12, 25))
canvas.save(STORY / "secured.png", optimize=True)

art = {n: np.array(Image.open(STORY / f"{n}.png").convert("RGBA")) for n in ("secured", "worried", "sad")}


def poly(*pts):
    m = np.zeros((420, 420), np.uint8)
    cv2.fillPoly(m, [np.array(pts, np.int32)], 255)
    return m


def rect(x0, y0, x1, y1):
    return poly((x0, y0), (x1, y0), (x1, y1), (x0, y1))


def mirror(a, about):
    """Flip left to right about the vertical line x = about."""
    return cv2.warpAffine(a, np.float32([[-1, 0, 2 * about], [0, 1, 0]]), (420, 420), flags=cv2.INTER_NEAREST)


# Where each pose's eyes and mouth are.
FACE = {
    "secured": [rect(135, 186, 192, 214), poly((232, 186), (246, 174), (263, 174), (273, 181), (279, 192), (281, 205), (278, 213), (273, 220), (233, 220)), rect(184, 233, 236, 272)],
    "worried": [rect(136, 179, 185, 210), rect(235, 179, 284, 210), rect(179, 232, 241, 260)],
    "sad": [rect(137, 186, 184, 199), rect(236, 186, 283, 199), rect(178, 241, 241, 266)],
}


def skin_fill(img, holes):
    """Paint the holes from the surrounding skin, ignoring hair and line work."""
    mask = np.zeros((420, 420), np.uint8)
    for h in holes:
        mask |= h
    grown = cv2.dilate(mask, np.ones((15, 15), np.uint8))
    rgb = img[..., :3].astype(np.float32)
    skin = (rgb.min(2) > 195) & (rgb[..., 2] >= rgb[..., 0])
    ys, xs = np.nonzero((grown > 0) & (mask == 0) & skin)
    hy, hx = np.nonzero((grown > 0) & ((mask > 0) | ~skin))
    tmp = img[..., :3].copy()
    for c in range(3):
        k = np.linalg.lstsq(np.c_[xs, ys, np.ones_like(xs)].astype(np.float32), rgb[ys, xs, c], rcond=None)[0]
        tmp[hy, hx, c] = np.clip(np.c_[hx, hy, np.ones_like(hx)] @ k, 0, 255)
    tmp = cv2.inpaint(tmp, mask, 6, cv2.INPAINT_NS)
    out = img.copy()
    out[..., :3][mask > 0] = tmp[mask > 0]
    return out


blank = {n: skin_fill(art[n], FACE[n]) for n in art}


def place(part, pose):
    """A face part laid over a pose, as the app does it."""
    x, y, grow = POSE[pose]
    m = np.float32([[grow, 0, x + (BOX[0] - CANON[0]) * grow], [0, grow, y + (BOX[1] - CANON[1]) * grow]])
    return Image.fromarray(cv2.warpAffine(np.ascontiguousarray(part), m, (420, 420), flags=cv2.INTER_NEAREST))


# --- the generated sheet ------------------------------------------------------
# faces_source.webp: the same character 17 times with one feature changed each.
# Positions below are for a 2576 px wide copy of it.
SHEET = cv2.resize(np.array(Image.open(HERE / "faces_source.webp").convert("RGB")), (2576, 1449),
                   interpolation=cv2.INTER_AREA)
CELL = 385
EYES = (192.5, 182.5)  # between the eyes, inside a cell
SCALE = 1.148          # sheet pixels per secured.png pixel


def cell(n):
    col, row = (n - 1) % 6, (n - 1) // 6
    x, y = [40, 462, 884, 1307, 1729, 2151][col], [40, 512, 983][row]
    return SHEET[y - 8:y + CELL + 8, x - 8:x + CELL + 8]


BASE = cell(1)


def aligned(n):
    """Cell n shifted onto the blank cell, matched on the top of the head."""
    c = cell(n)
    hit = cv2.matchTemplate(c, BASE[60:150, 110:290], cv2.TM_SQDIFF)
    _, _, (x, y), _ = cv2.minMaxLoc(hit)
    return cv2.warpAffine(c, np.float32([[1, 0, 110 - x], [0, 1, 60 - y]]), c.shape[1::-1], flags=cv2.INTER_NEAREST,
                          borderValue=(255, 255, 255))


light_skin = (BASE.min(2) > 215).astype(np.uint8)
_, labels = cv2.connectedComponents(light_skin, connectivity=4)
FACE_MASK = (labels == labels[int(EYES[1]) + 30, int(EYES[0])]).astype(np.uint8)
FACE_MASK = cv2.dilate(FACE_MASK, np.ones((5, 5), np.uint8))


def box(dx0, dy0, dx1, dy1):
    """A region of a cell, measured from between the eyes (cells are padded 8 px)."""
    m = np.zeros(BASE.shape[:2], bool)
    x, y = EYES[0] + 8, EYES[1] + 8
    m[int(y + dy0):int(y + dy1), int(x + dx0):int(x + dx1)] = True
    return m


def to_parts(img, mask, dx=0, dy=0):
    """Move feature pixels from a cell into the shared part box."""
    cx, cy = CANON
    bx, by, w, h = BOX
    k = 1 / SCALE
    m = np.float32([[k, 0, cx - (EYES[0] + 8) * k - bx + dx], [0, k, cy - (EYES[1] + 8) * k - by + dy]])
    alpha = mask.astype(np.float32)
    pre = img.astype(np.float32) * alpha[..., None]
    pre = cv2.warpAffine(pre, m, (w, h), flags=cv2.INTER_LINEAR)
    alpha = cv2.warpAffine(alpha, m, (w, h), flags=cv2.INTER_LINEAR)
    rgb = pre / np.maximum(alpha, 1e-3)[..., None]
    return np.dstack([np.clip(rgb, 0, 255), np.where(alpha >= 0.45, 255, 0)]).astype(np.uint8)


def feature(n, region, lo=26, inside=True, smallest=24):
    c = aligned(n)
    diff = np.abs(c.astype(int) - BASE.astype(int)).max(2)
    mask = (diff > lo) & region
    if inside:
        mask &= FACE_MASK > 0
    # The generator redraws every edge slightly differently; drop those specks.
    _, lab, stats, _ = cv2.connectedComponentsWithStats(mask.astype(np.uint8), connectivity=8)
    mask &= stats[lab, cv2.CC_STAT_AREA] >= smallest
    return to_parts(c, mask)


eye_box = box(-72, -22, -11, 21) | box(11, -22, 72, 21)
mouth_box = box(-34, 30, 34, 80)
eyes_open = feature(2, eye_box, smallest=60)
PARTS = {f"eyes_{name}": feature(n, eye_box, smallest=60) for n, name in
         [(3, "half"), (4, "closed"), (5, "happy"), (6, "wink"), (7, "squeeze"), (8, "teary")]}
PARTS |= {f"mouth_{name}": feature(n, mouth_box) for n, name in
          [(9, "smile"), (10, "small"), (11, "wide"), (12, "wavy"), (13, "pout")]}
PARTS["mouth_cry"] = feature(16, mouth_box)
PARTS["fx_blush"] = feature(14, box(-70, 20, 70, 48), lo=14)
PARTS["fx_tears"] = feature(16, box(-72, 17, -22, 82) | box(22, 17, 72, 82), lo=22)


def over(a, b):
    out = a.copy()
    m = b[..., 3] > 0
    out[m] = b[m]
    return out


def coloured(n, regions, dx=0, dy=0):
    """Free-standing effects: the blue-ish pixels that aren't in the blank cell."""
    c = aligned(n)
    v = c.astype(int)
    blue = (v[..., 2] > 190) & (v[..., 2] - v[..., 0] > 25) & (v[..., 1] > 130)
    changed = np.abs(v - BASE.astype(int)).max(2) > 26
    mask = np.zeros(BASE.shape[:2], bool)
    for x0, y0, x1, y1 in regions:
        mask[y0 + 8:y1 + 8, x0 + 8:x1 + 8] = True
    return to_parts(c, mask & blue & changed, dx, dy)


PARTS["fx_sweat"] = coloured(15, [(240, 105, 278, 156)])
# Sparkles are kept as they are.
PARTS["fx_sparkles"] = np.array(Image.open(HERE / "fx_sparkles.png").convert("RGBA"))

# The iris is split off the open eyes so it can follow the cursor.
rgb = eyes_open[..., :3].astype(int)
blue = (eyes_open[..., 3] > 0) & (rgb[..., 2] - rgb[..., 0] > 70)
yy, xx = np.mgrid[:BOX[3], :BOX[2]]
iris_at = np.zeros(blue.shape, bool)
for side in (xx < 109, xx >= 109):
    ys, xs = np.nonzero(blue & side)
    x, y = (np.percentile(xs, 3) + np.percentile(xs, 97)) / 2, (np.percentile(ys, 3) + np.percentile(ys, 97)) / 2
    rx, ry = (np.percentile(xs, 97) - np.percentile(xs, 3)) / 2 + 1.5, (np.percentile(ys, 97) - np.percentile(ys, 3)) / 2 + 2.5
    iris_at |= (((xx - x) / rx) ** 2 + ((yy - y + 1) / ry) ** 2 <= 1)
iris = eyes_open.copy()
core = cv2.erode(iris_at.astype(np.uint8), np.ones((7, 7), np.uint8)) > 0  # keeps the highlights
iris[~iris_at | (~core & (rgb.min(2) > 150)), 3] = 0
iris[core & (iris[..., 3] == 0)] = (245, 248, 255, 255)
white = eyes_open.copy()
fill = iris_at & (eyes_open[..., 3] > 0)
white[fill, :3] = (224, 232, 248)
PARTS["eyes_white"], PARTS["eyes_iris"] = white, iris


def save(name, a):
    Image.fromarray(a).save(HERE / f"{name}.png")


for n, a in PARTS.items():
    save(n, a)

# A closed smile in the colour of her own mouth.
smile = PARTS["mouth_smile"].copy()
smile[smile[..., 3] > 0, :3] = (110, 48, 70)
PARTS["mouth_art_smile"] = smile

# --- connecting: eyes shut, a little smile, sparkles --------------------------
made = Image.fromarray(blank["secured"])
for part in ("eyes_happy", "mouth_art_smile"):
    made.alpha_composite(place(PARTS[part], "transform"))
made.alpha_composite(place(PARTS["fx_sparkles"], "transform"))
glint = Image.fromarray(PARTS["fx_sparkles"]).crop((0, 0, 60, 60))
for at in ((14, 120), (352, 150), (40, 330), (338, 338)):
    made.alpha_composite(glint, at)
made.save(STORY / "transform.png", optimize=True)
art["transform"] = np.array(made)
blank["transform"] = blank["secured"]
FACE["transform"] = FACE["secured"]

# --- what the app draws over the story art -----------------------------------
# patch_* hides a pose's own eyes or mouth; it is cropped to PATCH.
PATCH = (100, 130, 220, 160)
for n in art:
    for part, regions in (("eyes", FACE[n][:2]), ("mouth", FACE[n][2:])):
        x, y, w, h = PATCH
        out = blank[n].copy()
        changed = np.abs(out[..., :3].astype(int) - art[n][..., :3].astype(int)).max(2) > 9
        changed = cv2.dilate(changed.astype(np.uint8), np.ones((3, 3), np.uint8))
        out[..., 3] = np.where((np.maximum.reduce(regions) > 0) & (changed > 0), out[..., 3], 0)
        save(f"patch_{part}_{n}", out[y:y + h, x:x + w])


def own_mouth(pose, shrink=1.0):
    """A mouth in the art's own colours, moved into the shared part box."""
    a = art[pose]
    diff = np.abs(a[..., :3].astype(int) - blank[pose][..., :3].astype(int)).max(2)
    mask = (FACE[pose][2] > 0) & (diff > 10)
    ys, xs = np.nonzero(mask)
    mx, my = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2
    ax, ay, k = POSE[pose]
    cx, cy = CANON
    s = shrink / k
    # The mouth's centre keeps its place relative to the eyes.
    tx, ty = cx + (mx - ax) / k - BOX[0], cy + (my - ay) / k - BOX[1]
    m = np.float32([[s, 0, tx - mx * s], [0, s, ty - my * s]])
    out = a.copy()
    out[..., 3] = np.where(mask, 255, 0)
    out = cv2.warpAffine(out, m, (BOX[2], BOX[3]), flags=cv2.INTER_NEAREST)
    return out


save("mouth_art_small", own_mouth("secured", 0.6))
save("mouth_art_smile", smile)

# --- the sheet --------------------------------------------------------------
base = Image.fromarray(blank["secured"])
# As on the source sheet: cell 1 is blank, every other cell is a whole face.
OPEN = ["eyes_white", "eyes_iris"]
SMILE = "mouth_art_smile"
cells = [[]]
cells += [[*OPEN, SMILE]]
cells += [[f"eyes_{n}", SMILE] for n in ("half", "closed", "happy", "wink", "squeeze", "teary")]
cells += [[*OPEN, f"mouth_{n}"] for n in ("smile", "small", "wide", "wavy", "pout")]
cells += [[*OPEN, SMILE, f"fx_{n}"] for n in ("blush", "sweat", "tears", "sparkles")]
sheet = Image.new("RGBA", (6 * 420, 3 * 420), (9, 12, 22, 255))
for i, names in enumerate(cells):
    cell = base.copy()
    for n in names:
        cell.alpha_composite(place(PARTS[n], "secured"))
    sheet.alpha_composite(cell, ((i % 6) * 420, (i // 6) * 420))
sheet.convert("RGB").resize((1680, 840), Image.LANCZOS).save(HERE / "sheet.png")
