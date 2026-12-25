"""Turn the source drawings into the 80x80 faces the bubbles use.
Needs Pillow. Run from the repo root: python3 tools/faces.py"""
from PIL import Image

# Sources are 640px square with a transparent background. CROP frames the head
# and paws like the main mascot does.
CROP = (128, 112, 516, 500)

for name in ('worried', 'sad'):
    face = Image.open(f'assets/faces/{name}.png').convert('RGBa').crop(CROP)
    face = face.resize((80, 80), Image.BOX).convert('RGBA')
    face.putalpha(face.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
    open(f'assets/mascot_{name}.rgba', 'wb').write(face.tobytes())
