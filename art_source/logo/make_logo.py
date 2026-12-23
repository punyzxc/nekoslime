"""Draws the name of the game: letters of Onest melted into soft round ones, ears, a smile and a spark.

python art_source/logo/make_logo.py <folder>     writes logo_night.png and logo_day.png
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(sys.argv[1])
K = 2  # drawn this much bigger and then reduced
W, H = 1480 * K, 540 * K
EM = 258 * K
BASE = 410 * K

yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
font = ImageFont.truetype(str(ROOT / "assets/fonts/onest/Onest-Variable.ttf"), EM)
font.set_variation_by_axes([690])


def blur(a, r):
    return np.asarray(Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), dtype=np.float32) / 255


def step(a, at, soft):
    t = np.clip((a - at) / soft + 0.5, 0, 1)
    return t * t * (3 - 2 * t)


def word(text, x):
    """Corners melt when a letter is blurred and cut again at one level."""
    out = np.zeros((H, W), np.float32)
    for letter in text:
        im = Image.new("L", (W, H))
        ImageDraw.Draw(im).text((x, BASE), letter.replace("i", "ı"), font=font, fill=255, anchor="ls")
        a = np.asarray(im, dtype=np.float32) / 255
        a = step(blur(a, 0.026 * EM), 0.46, 0.10)
        a = step(blur(a, 0.013 * EM), 0.45, 0.14)
        if letter == "i":
            dot = np.hypot(xx - x - font.getlength("i") / 2, yy - BASE + 0.735 * EM)
            a = np.maximum(a, step(-dot / EM, -0.084, 0.008))
        out = np.maximum(out, a)
        x += font.getlength(letter) + 0.020 * EM
    return out, x


def curve(points, wide):
    """A smooth line through points, as wide as `wide(t)`."""
    im = Image.new("L", (W, H))
    d = ImageDraw.Draw(im)
    n = len(points) - 1
    for i in range(n):
        p = [points[min(max(i + k, 0), n)] for k in (-1, 0, 1, 2)]
        for s in range(160):
            t = s / 160
            x, y = (0.5 * (2 * p[1][j] + (p[2][j] - p[0][j]) * t + (2 * p[0][j] - 5 * p[1][j] + 4 * p[2][j] - p[3][j]) * t * t + (3 * p[1][j] - p[0][j] - 3 * p[2][j] + p[3][j]) * t**3) for j in (0, 1))
            r = wide((i + t) / n)
            d.ellipse((x - r, y - r, x + r, y + r), fill=255)
    return blur(np.asarray(im, dtype=np.float32) / 255, 1.2)


def color(h):
    return np.array([int(h[i : i + 2], 16) for i in (0, 2, 4)], np.float32) / 255


def ramp(a, b, t):
    return color(a) + (color(b) - color(a)) * np.clip(t, 0, 1)[..., None]


left = 70 * K
neko, middle = word("Neko", left)
slime, right = word("Slime", middle)
s = middle + 0.02 * EM
ears = curve(
    [(s + EM * x, BASE - EM * y) for x, y in [(-0.06, 0.80), (0.02, 1.04), (0.14, 1.235), (0.25, 1.20), (0.36, 1.075), (0.55, 1.05), (0.74, 1.075), (0.85, 1.20), (0.96, 1.235), (1.08, 1.04), (1.16, 0.80)]],
    lambda t: 0.021 * EM,
)
smile = curve([(s + EM * (0.16 + 0.95 * t), BASE + EM * (0.150 + 0.115 * math.sin(math.pi * t))) for t in (i / 12 for i in range(13))], lambda t: EM * (0.004 + 0.018 * math.sin(math.pi * t)))
cx, cy, r = left + 0.80 * EM, BASE - 0.90 * EM, 0.125 * EM
q = np.sqrt(np.abs(xx - cx) / r) + np.sqrt(np.abs(yy - cy) / r)
spark = step(blur((q < 1).astype(np.float32), 0.010 * EM), 0.34, 0.2)


def draw(name, neko_c, slime_c, ears_c, smile_c, spark_c, shade, shade_a, gloss):
    down = (yy - (BASE - 0.74 * EM)) / (0.78 * EM)
    along = (xx - middle) / (right - middle)
    parts = [
        (neko, ramp(*neko_c, down)),
        (slime, ramp(*slime_c[:2], down) * (1 - 0.55 * np.clip(along, 0, 1)[..., None]) + ramp(*slime_c[2:], down) * 0.55 * np.clip(along, 0, 1)[..., None]),
        (ears, ramp(*ears_c, (xx - s) / (1.1 * EM))),
        (smile, ramp(*smile_c, (xx - s) / (1.1 * EM))),
        (spark, ramp(spark_c, spark_c, down)),
    ]
    solid = np.maximum.reduce([p[0] for p in parts])
    rgb = np.zeros((H, W, 3), np.float32)
    for a, c in parts:
        rgb = rgb * (1 - a[..., None]) + c * a[..., None]
    # light from above rests on the upper edge of every letter, the lower one is a little deeper
    soft = blur(solid, 0.022 * EM)
    lit = np.roll(soft, int(0.018 * EM), 0) - np.roll(soft, -int(0.018 * EM), 0)
    rgb = np.clip(rgb + np.clip(-lit, 0, 1)[..., None] * gloss - np.clip(lit, 0, 1)[..., None] * gloss * 0.55, 0, 1)
    under = np.roll(blur(solid, 0.034 * EM), int(0.020 * EM), 0) * shade_a
    mix = np.broadcast_to(color(shade), rgb.shape)
    alpha = solid + under * (1 - solid)
    out = (rgb * solid[..., None] + mix * (under * (1 - solid))[..., None]) / np.maximum(alpha, 1e-4)[..., None]
    im = Image.fromarray((np.clip(np.dstack([out, alpha]), 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")
    assert right < W - 40 * K, "the word does not fit"
    im.resize((W // K, H // K), Image.LANCZOS).save(OUT / name, optimize=True)


draw("logo_night.png", ("FFFBF2", "F1D6CF"), ("DDBDFF", "B27DFA", "F0B4F4", "CF86EE"), ("FFC27C", "F39AC4"), ("C9A2FF", "F3A9DC"), "FFF3E4", "150C2A", 0.42, 0.30)
draw("logo_day.png", ("8A66A8", "5C4080"), ("A46CF0", "8347D2", "CE6CC8", "A94BB4"), ("F0955A", "D9669F"), ("9A62E0", "D66AB4"), "E89A5C", "FFFFFF", 0.42, 0.22)
