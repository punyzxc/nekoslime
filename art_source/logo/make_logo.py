"""Cuts the letters of the name of the game out of paper: every letter and its white edge apart, so the game can move them.

python art_source/logo/make_logo.py <folder>     writes logo.png and logo.json
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(sys.argv[1])
SHARP = 1.5  # pixels of the picture for one pixel of the interface
FINE = 2  # drawn this much bigger and then reduced
EM, EDGE, AIR = 178, 25, -5
CELL = (244, 268)  # room for one letter with its edge
# letter, how it is turned, how much lower it stands
ROWS = [[("N", -5, 0), ("e", 4, 8), ("k", -3, -4), ("o", 5, 6)], [("S", -4, 0), ("l", 5, -6), ("i", -4, 4), ("m", 3, 0), ("e", -5, 8)]]
STEP = (66, 148)  # the second word starts here

k = SHARP * FINE
font = ImageFont.truetype(str(ROOT / "assets/fonts/neko-maru/NekoMaru-Bold.ttf"), round(EM * k))
size = tuple(round(c * k) for c in CELL)
small = tuple(round(c * SHARP) for c in CELL)


def grow(mask, r):
    """The shape covered by a round brush that walks over the letter."""
    n = [2 * s for s in mask.shape]
    y, x = np.mgrid[0 : n[0], 0 : n[1]]
    y, x = np.minimum(y, n[0] - y), np.minimum(x, n[1] - x)
    brush = np.hypot(x, y) <= r
    return np.fft.irfft2(np.fft.rfft2(mask, n) * np.fft.rfft2(brush), n)[: mask.shape[0], : mask.shape[1]] > 0.5


def without_holes(mask):
    """An edge is cut only from the outside."""
    im = Image.fromarray((mask * 255).astype(np.uint8)).copy()
    ImageDraw.floodfill(im, (0, 0), 128)
    return np.asarray(im) != 128


letters, cuts, fills = [], [], []
for row, line in enumerate(ROWS):
    x = row * STEP[0]
    for letter, turn, low in line:
        wide = font.getlength(letter) / k
        im = Image.new("L", size)
        ImageDraw.Draw(im).text((size[0] / 2, size[1] * 0.70), letter, font=font, fill=255, anchor="ms")
        fill = np.asarray(im) > 127
        cut = without_holes(grow(fill, EDGE * k))
        for mask, to in ((cut, cuts), (fill, fills)):
            to.append(Image.fromarray((mask * 255).astype(np.uint8)).resize(small, Image.LANCZOS))
        letters.append({"word": row, "x": round(x + wide / 2 - CELL[0] / 2, 1), "y": row * STEP[1] + low, "turn": turn})
        x += wide + AIR

n = len(letters)
sheet = Image.new("L", (small[0] * n, small[1] * 2))
for i in range(n):
    sheet.paste(cuts[i], (i * small[0], 0))
    sheet.paste(fills[i], (i * small[0], small[1]))
white = Image.new("L", sheet.size, 255)
Image.merge("LA", (white, sheet)).save(OUT / "logo.png", optimize=True)
low = min(l["x"] for l in letters)
for l in letters:
    l["x"] = round(l["x"] - low, 1)
(OUT / "logo.json").write_text(json.dumps({"cell": CELL, "letters": letters}) + "\n", encoding="utf8", newline="\n")
print(sheet.size, (OUT / "logo.png").stat().st_size)
