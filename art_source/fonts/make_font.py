"""Makes the two fonts of the game out of Onest (SIL OFL): the same bones, but every corner is worn round like a sticker cut with small scissors.
The signs of the interface from `signs.svg` are letters of the same fonts.

python art_source/fonts/make_font.py <folder>     writes NekoMaru-Bold.ttf and NekoMaru-Medium.ttf
"""
import io
import sys
import xml.etree.ElementTree as ET
from multiprocessing import Pool
from pathlib import Path

import numpy as np
from fontTools import subset
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = HERE / "onest/Onest-Variable.ttf"
# weight of the bones, radius of the scissors, how much fatter the letters get, extra air between them; all in units of 1/1000 em
STYLES = {"Bold": (820, 56, 6, 14), "Medium": (600, 40, 5, 10)}
PX = 560  # letters are drawn this big and traced
SIDE = 1080
LEFT, BASE = 210, 760
WORKERS = 6
SIGNS = "×÷«»—–…·•←↑→↓№°‘’“”„"


def letters():
    """Russian and English; the same letters as `fits_a_name`."""
    return [*range(0x20, 0x7F), 0x401, *range(0x410, 0x450), 0x451, *(ord(c) for c in SIGNS)]


def disc(r):
    """Spectrum of a round brush."""
    y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float32)
    x, y = np.minimum(x, SIDE - x), np.minimum(y, SIDE - y)
    d = np.clip(r + 0.5 - np.hypot(x, y), 0, 1)
    return np.fft.rfft2(d)


def soft(r):
    y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float32)
    x, y = np.minimum(x, SIDE - x), np.minimum(y, SIDE - y)
    g = np.exp(-(x * x + y * y) / (2 * r * r))
    return np.fft.rfft2(g / g.sum())


def grow(a, brush):
    """The shape covered by a brush whose middle walks over `a`."""
    return np.clip(np.fft.irfft2(np.fft.rfft2(a) * brush, s=a.shape), 0, 1)


def trace(a):
    """Closed lines where the picture crosses one half, inside on the left."""
    inside = a > 0.5
    lines = {}

    def cut(p, q):
        (x0, y0), (x1, y1) = p, q
        va, vb = a[y0, x0], a[y1, x1]
        t = (0.5 - va) / (vb - va)
        return (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)

    code = inside[:-1, :-1] * 1 + inside[:-1, 1:] * 2 + inside[1:, 1:] * 4 + inside[1:, :-1] * 8
    # sides of a cell: 0 top, 1 right, 2 bottom, 3 left; where a line comes in and goes out
    table = {1: [(3, 0)], 2: [(0, 1)], 3: [(3, 1)], 4: [(1, 2)], 5: [(3, 0), (1, 2)], 6: [(0, 2)], 7: [(3, 2)],
             8: [(2, 3)], 9: [(2, 0)], 10: [(0, 1), (2, 3)], 11: [(2, 1)], 12: [(1, 3)], 13: [(1, 0)], 14: [(0, 3)]}
    for y, x in zip(*np.nonzero((code > 0) & (code < 15))):
        side = [((x, y), (x + 1, y)), ((x + 1, y), (x + 1, y + 1)), ((x, y + 1), (x + 1, y + 1)), ((x, y), (x, y + 1))]
        key = [("h", x, y), ("v", x + 1, y), ("h", x, y + 1), ("v", x, y)]
        for i, o in table[code[y, x]]:
            lines[key[i]] = (key[o], cut(*side[i]))
    out = []
    while lines:
        start = next(iter(lines))
        at, line = start, []
        while at in lines:
            to, p = lines.pop(at)
            line.append(p)
            at = to
        if len(line) > 12:
            out.append(np.array(line))
    return out


def thin(line, step, flat):
    """Fewer points: evenly spaced on curves, none in the middle of straight parts."""
    closed = np.vstack([line, line[:1]])
    way = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(closed, axis=0).T))])
    n = max(8, int(round(way[-1] / step)))
    at = np.linspace(0, way[-1], n, endpoint=False)
    p = np.stack([np.interp(at, way, closed[:, i]) for i in (0, 1)], 1)
    keep = np.ones(n, bool)
    before, after = np.roll(p, 1, 0), np.roll(p, -1, 0)
    d = after - before
    e = p - before
    bend = np.abs(d[:, 0] * e[:, 1] - d[:, 1] * e[:, 0]) / np.maximum(np.hypot(*d.T), 1e-6)
    straight = bend < flat
    # a straight run keeps its first and last points, that is enough for the spline to stay on it
    keep[straight & np.roll(straight, 1) & np.roll(straight, -1)] = False
    return p[keep] if keep.sum() >= 4 else p


def flat(path):
    """An outline of SVG as closed or open lines."""
    pen = RecordingPen()
    parse_path(path, pen)
    lines, at = [], None
    for what, points in pen.value:
        if what == "moveTo":
            lines.append([points[0]])
        elif what == "lineTo":
            lines[-1].append(points[0])
        elif what in ("curveTo", "qCurveTo"):
            p = np.array([at, *points], float)
            t = np.linspace(0, 1, 17)[1:, None]
            if len(p) == 4:
                q = (1 - t) ** 3 * p[0] + 3 * (1 - t) ** 2 * t * p[1] + 3 * (1 - t) * t * t * p[2] + t**3 * p[3]
            else:
                q = (1 - t) ** 2 * p[0] + 2 * (1 - t) * t * p[1] + t * t * p[2]
            lines[-1].extend(map(tuple, q))
        elif what == "closePath":
            lines[-1].append(lines[-1][0])
        if points:
            at = points[-1]
    return lines


def oval(cx, cy, rx, ry, turn=0.0):
    a = np.linspace(0, 2 * np.pi, 65)
    c, s = np.cos(turn), np.sin(turn)
    x, y = rx * np.cos(a), ry * np.sin(a)
    return list(zip(cx + x * c - y * s, cy + x * s + y * c))


def sign(symbol, k):
    """Draws a sign, 24 units wide, `k` pixels a unit, its middle in the middle of the picture."""
    out = np.zeros((SIDE, SIDE), bool)
    here = lambda line: [((x - 12) * k + SIDE / 2, (y - 12) * k + SIDE / 2) for x, y in line]

    def walk(e, look):
        nonlocal out
        look = {**look, **e.attrib}
        kind = e.tag.rsplit("}", 1)[-1]
        n = lambda key: float(look.get(key, 0))
        lines = []
        if kind == "path":
            lines = flat(look["d"])
        elif kind == "circle":
            lines = [oval(n("cx"), n("cy"), n("r"), n("r"))]
        elif kind == "ellipse":
            turn = float(look["transform"].split("(")[1].split()[0]) if "transform" in look else 0.0
            lines = [oval(n("cx"), n("cy"), n("rx"), n("ry"), np.radians(turn))]
        elif kind == "rect":
            r, x, y, w, h = n("rx"), n("x"), n("y"), n("width"), n("height")
            corner = lambda cx, cy, a: [(cx + r * np.cos(t), cy + r * np.sin(t)) for t in np.linspace(a, a + np.pi / 2, 13)]
            lines = [corner(x + w - r, y + h - r, 0) + corner(x + r, y + h - r, np.pi / 2) + corner(x + r, y + r, np.pi) + corner(x + w - r, y + r, 1.5 * np.pi)]
        for paint, stroke in ((look.get("fill", "ink"), False), (look.get("stroke", "none"), True)):
            if paint == "none" or not lines:
                continue
            mine = np.zeros((SIDE, SIDE), bool)
            for line in lines:
                im = Image.new("1", (SIDE, SIDE))
                d = ImageDraw.Draw(im)
                p = here(line)
                if stroke:
                    w = n("stroke-width") * k
                    d.line(p, fill=1, width=round(w))
                    for x, y in p:
                        d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=1)
                    mine |= np.asarray(im)
                else:
                    d.polygon(p, fill=1)
                    mine ^= np.asarray(im)
            out = out & ~mine if paint == "hole" else out | mine
        for child in e:
            walk(child, {key: v for key, v in look.items() if key in ("fill", "stroke", "stroke-width")})

    for child in symbol:
        walk(child, {})
    return out.astype(np.float32)


def outline(job):
    """The lines of one letter or sign, in units of the font."""
    font, what, scissors, fat, air = job
    k = PX / 1000
    calm = disc_cache(-4.5 * k)
    if isinstance(what, str):
        im = Image.new("L", (SIDE, SIDE))
        pen = ImageFont.truetype(io.BytesIO(font), PX)
        ImageDraw.Draw(im).text((LEFT, BASE), what, font=pen, fill=255, anchor="ls")
        a = np.asarray(im, np.float32) / 255
        if a.max() > 0:
            a = np.fft.irfft2(np.fft.rfft2(worn(a, scissors, fat)) * calm, s=a.shape)
        zero = (LEFT - air / 2 * k, BASE)
    else:
        symbol = list(ET.parse(HERE / "signs.svg").getroot())[what]
        a = np.fft.irfft2(np.fft.rfft2(sign(symbol, PX / 24)) * calm, s=(SIDE, SIDE))
        zero = (SIDE / 2 - PX / 2, SIDE / 2)
    lines = [thin(line, 15 * k, 0.10) for line in trace(a)]
    return [np.stack([(p[:, 0] - zero[0]) / k, (zero[1] - p[:, 1]) / k], 1) for p in lines]


def worn(a, scissors, fat):
    """The letter with round corners."""
    k = PX / 1000
    solid = lambda v: (v > 0.5).astype(np.float32)
    # opening with a disc: corners that stick out become round
    round_ = grow(solid(1 - grow(1 - a, disc_cache(scissors * k))), disc_cache((scissors + fat) * k))
    # what the scissors took away is either a corner, which is thin, or a whole stroke like the bar of «e»: there the letter
    # stays as it was drawn, only its own corners are worn by smaller scissors
    lost = a * solid(1 - grow(solid(round_), disc_cache(3 * k)))
    fine = 24 * k
    stroke = solid(1 - grow(1 - lost, disc_cache(fine)))
    near = solid(grow(stroke, disc_cache(fine + 46 * k)))
    whole = np.maximum(solid(round_), near * solid(grow(solid(1 - grow(1 - a, disc_cache(fine))), disc_cache(fine + fat * k))))
    # and no slits: where two strokes meet, the paper stays whole
    slit = disc_cache(15 * k)
    whole = 1 - solid(grow(1 - solid(grow(whole, slit)), slit))
    return solid(whole)


def build(name, weight, scissors, fat, air):
    font = instancer.instantiateVariableFont(TTFont(SOURCE), {"wght": weight})
    options = subset.Options(layout_features=["kern", "mark", "mkmk", "ccmp"], notdef_outline=True, hinting=False)
    chosen = subset.Subsetter(options)
    chosen.populate(unicodes=letters())
    chosen.subset(font)
    bytes_ = io.BytesIO()
    font.save(bytes_)
    glyf, hmtx, cmap = font["glyf"], font["hmtx"], font.getBestCmap()
    seen = {}
    for code, glyph in cmap.items():
        seen.setdefault(glyph, code)
    empty = lambda glyph: seen.get(glyph) is None or chr(seen[glyph]).isspace()
    drawn = [g for g in font.getGlyphOrder() if not empty(g)]
    for glyph in font.getGlyphOrder():
        if empty(glyph):
            width, _ = hmtx[glyph]
            hmtx[glyph] = (width + (air if width else 0), 0)
            if glyph in seen or glyph == ".notdef":
                glyf[glyph] = TTGlyphPen(None).glyph()
    count = len(list(ET.parse(HERE / "signs.svg").getroot()))
    signs = [f"sign{i}" for i in range(count)]
    jobs = [(bytes_.getvalue(), what, scissors, fat, air) for what in [*(chr(seen[g]) for g in drawn), *range(count)]]
    with Pool(WORKERS) as pool:
        lines = pool.map(outline, jobs, chunksize=4)
    # a line of text is as high as the letters can be; a sign hangs in the middle of it
    middle = (font["hhea"].ascent + font["hhea"].descent) / 2
    font.setGlyphOrder([*font.getGlyphOrder(), *signs])
    for glyph, line in zip([*drawn, *signs], lines):
        pen = TTGlyphPen(None)
        up = middle if glyph in signs else 0
        for p in line:
            pen.qCurveTo(*[(int(round(x)), int(round(y + up))) for x, y in p], None)
            pen.closePath()
        glyf[glyph] = pen.glyph()
        glyf[glyph].recalcBounds(glyf)
        hmtx[glyph] = (1000 if glyph in signs else hmtx[glyph][0] + air, getattr(glyf[glyph], "xMin", 0))
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap.update({0xE000 + i: g for i, g in enumerate(signs)})
    family = "Neko Maru"
    for r in list(font["name"].names):
        if r.nameID in (1, 3, 4, 6, 16, 17, 25, 2):
            font["name"].removeNames(nameID=r.nameID)
    for i, text in {1: family, 2: "Regular", 3: f"{family} {name}", 4: f"{family} {name}", 6: f"NekoMaru-{name}", 16: family, 17: name}.items():
        font["name"].setName(text, i, 3, 1, 0x409)
    font["OS/2"].usWeightClass = {"Bold": 700, "Medium": 500}[name]
    for table in ("STAT", "avar", "gvar", "fvar", "HVAR", "MVAR", "DSIG", "gasp"):
        if table in font:
            del font[table]
    return font


CACHE = {}


def disc_cache(r):
    """Brushes are used again and again; a negative radius means a soft one."""
    if r not in CACHE:
        CACHE[r] = disc(r) if r > 0 else soft(-r)
    return CACHE[r]


if __name__ == "__main__":
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for name, style in STYLES.items():
        if len(sys.argv) > 2 and name not in sys.argv[2:]:
            continue
        font = build(name, *style)
        font.save(out / f"NekoMaru-{name}.ttf")
        print(name, len(font.getGlyphOrder()), "glyphs", (out / f"NekoMaru-{name}.ttf").stat().st_size, "bytes")
