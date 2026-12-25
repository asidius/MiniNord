"""Turn assets/faces/*.svg into the 80x80 pixel art the bubbles use.
Needs PySide6 and Pillow. Run from the repo root."""
import re
from collections import Counter
from PySide6.QtCore import Qt
from PySide6.QtGui import QImage, QPainter
from PySide6.QtSvg import QSvgRenderer

SIZE, SUB = 80, 8


def pixelate(name):
    path = f'assets/faces/{name}.svg'
    # Edge blends snap back to the drawing's own colours.
    palette = {tuple(bytes.fromhex(c)) for c in re.findall(r'#([0-9a-f]{6})', open(path).read())}
    big = QImage(SIZE * SUB, SIZE * SUB, QImage.Format_RGBA8888)
    big.fill(Qt.transparent)
    painter = QPainter(big)
    painter.setRenderHint(QPainter.Antialiasing)
    QSvgRenderer(path).render(painter)
    painter.end()
    data, snapped, out = bytes(big.constBits()), {}, bytearray()
    for y in range(SIZE):
        for x in range(SIZE):
            seen = Counter()
            for sy in range(y * SUB, (y + 1) * SUB):
                start = (sy * SIZE * SUB + x * SUB) * 4
                for i in range(start, start + SUB * 4, 4):
                    if data[i + 3] > 127:
                        rgb = data[i:i + 3]
                        if rgb not in snapped:
                            snapped[rgb] = min(palette, key=lambda c: sum((a - b) ** 2 for a, b in zip(c, rgb)))
                        seen[snapped[rgb]] += 1
            solid = sum(seen.values()) > SUB * SUB // 2
            out += bytes((*seen.most_common(1)[0][0], 255)) if solid else bytes(4)
    open(f'assets/mascot_{name}.rgba', 'wb').write(out)


for face in ('worried', 'sad'):
    pixelate(face)
