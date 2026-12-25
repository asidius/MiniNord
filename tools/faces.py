"""Draw the worried and struggling faces from the mascot. Run from the repo root."""
from PIL import Image, ImageDraw

base = Image.frombytes('RGBA', (80, 80), open('assets/mascot.rgba', 'rb').read())
SKIN = base.getpixel((38, 55))
INK, TEAR, SHINE = (20, 30, 62, 255), (108, 190, 255, 255), (235, 248, 255, 255)
LIP, TONGUE = (150, 70, 96, 255), (247, 150, 160, 255)


def blank(im, boxes):
    """Paint skin over features, leaving the dark hair around them alone."""
    px = im.load()
    for x0, y0, x1, y1 in boxes:
        for y in range(y0, y1):
            for x in range(x0, x1):
                px[x, y] = SKIN


def lines(d, points):
    d.line(points, fill=INK, width=2)


def drop(d, x, y):
    d.polygon([(x + 1, y), (x + 3, y + 4), (x + 2, y + 6), (x, y + 6), (x - 1, y + 4)], fill=TEAR)
    d.point((x, y + 4), fill=SHINE)


# Worried: both eyes wide open, raised brows, a small "o" and tears welling up.
im = base.copy()
eye = base.crop((48, 47, 61, 58)).transpose(Image.FLIP_LEFT_RIGHT)
blank(im, [(19, 48, 34, 56), (32, 63, 48, 74)])
im.paste(eye, (20, 47))
d = ImageDraw.Draw(im)
lines(d, [(22, 45), (30, 42)])
lines(d, [(50, 42), (58, 45)])
d.ellipse((37, 65, 43, 72), fill=TONGUE, outline=LIP)
drop(d, 20, 57)
drop(d, 58, 57)
drop(d, 66, 30)
open('assets/mascot_worried.rgba', 'wb').write(im.tobytes())

# Struggling: eyes squeezed shut and a wobbly mouth.
im = base.copy()
blank(im, [(19, 47, 34, 57), (48, 47, 62, 59), (32, 63, 48, 74)])
d = ImageDraw.Draw(im)
lines(d, [(22, 48), (31, 52), (22, 56)])
lines(d, [(58, 48), (49, 52), (58, 56)])
d.line([(33, 69), (36, 66), (39, 69), (42, 66), (45, 69)], fill=LIP, width=2)
drop(d, 66, 30)
open('assets/mascot_sad.rgba', 'wb').write(im.tobytes())
