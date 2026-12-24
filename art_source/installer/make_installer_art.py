"""The icon of the game and the picture that is seen while it installs. Both are stickers from the album.

python art_source/installer/make_installer_art.py     writes packaging/icon.ico and packaging/splash.png

The cats are photographs from the game itself: NEKO_LOOK="portraits=6", robot step `portraits:<name>`.
"""
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "packaging"
NIGHT, DEEP, WORD, SOFT = "#2A3B63", "#3A4D7B", "#FFF0D2", "#B9C5E2"
CUT, TOMATO, RAMUNE = "#FFF6E2", "#EC5A42", "#3E9DB0"


def grow(alpha, r):
    """The shape with a round edge of `r` pixels around it."""
    a = np.asarray(alpha, float) / 255
    n = [2 * s for s in a.shape]
    y, x = np.mgrid[0 : n[0], 0 : n[1]]
    y, x = np.minimum(y, n[0] - y), np.minimum(x, n[1] - x)
    brush = np.clip(r + 0.5 - np.hypot(x, y), 0, 1)
    near = np.fft.irfft2(np.fft.rfft2(a, n) * np.fft.rfft2(brush), n)[: a.shape[0], : a.shape[1]]
    return Image.fromarray((np.clip(near, 0, 1) * 255).astype(np.uint8))


def sticker(name, wide, edge, turn=0.0, shadow=0.0):
    """A cat cut out of paper with a light edge, `wide` pixels across together with it."""
    cat = Image.open(HERE / f"{name}.png").convert("RGBA")
    k = (wide - 2 * edge) / cat.width
    cat = cat.resize((round(cat.width * k), round(cat.height * k)), Image.LANCZOS)
    air = round(edge + shadow * 3 + 2)
    size = (cat.width + 2 * air, cat.height + 2 * air)
    body = Image.new("RGBA", size)
    body.paste(cat, (air, air))
    cut = grow(body.getchannel("A"), edge)
    im = Image.new("RGBA", size)
    if shadow:
        dark = Image.new("RGBA", size, "#0B1330")
        soft = Image.new("L", size)
        soft.paste(cut, (0, round(shadow)))
        dark.putalpha(soft.filter(ImageFilter.GaussianBlur(shadow)).point(lambda v: round(v * 0.45)))
        im.alpha_composite(dark)
    paper = Image.new("RGBA", size, CUT)
    paper.putalpha(cut)
    im.alpha_composite(paper)
    im.alpha_composite(body)
    return im.rotate(turn, Image.BICUBIC, expand=True)


def icon():
    pictures = []
    for side in (256, 128, 64, 48, 32, 24, 16):
        # drawn big and reduced; the smaller the icon, the wider its edge
        fine = 1024
        edge = {256: 34, 128: 38, 64: 44, 48: 48}.get(side, 56)
        cat = sticker("lavender", fine, edge)
        cat = cat.crop(cat.getbbox())
        square = Image.new("RGBA", (fine, fine))
        square.alpha_composite(cat.resize((fine, round(cat.height * fine / cat.width)), Image.LANCZOS), (0, (fine - round(cat.height * fine / cat.width)) // 2))
        pictures.append(square.resize((side, side), Image.LANCZOS))
    pictures[0].save(OUT / "icon.ico", append_images=pictures[1:], sizes=[p.size for p in pictures])
    pictures[0].save(OUT / "icon.png", optimize=True)


def logo(wide):
    """The name of the game, put together the same way as on the first screen."""
    plan = json.loads((ROOT / "assets/ui/logo.json").read_text("utf8"))
    sheet = Image.open(ROOT / "assets/ui/logo.png")
    sheet = sheet.getchannel("A") if "A" in sheet.getbands() else sheet.convert("L")
    n = len(plan["letters"])
    w, h = sheet.width // n, sheet.height // 2
    k = w / plan["cell"][0]
    size = (round(700 * k), round(470 * k))
    im = Image.new("RGBA", size)
    for part in range(2):
        for i, letter in enumerate(plan["letters"]):
            mask = sheet.crop((w * i, h * part, w * (i + 1), h * (part + 1)))
            color = CUT if part == 0 else (TOMATO, RAMUNE)[letter["word"]]
            tile = Image.new("RGBA", (w, h), color)
            tile.putalpha(mask)
            tile = tile.rotate(-letter["turn"], Image.BICUBIC)
            im.alpha_composite(tile, (round((letter["x"] + 10) * k), round((letter["y"] + 10) * k)))
    im = im.crop(im.getbbox())
    return im.resize((wide, round(im.height * wide / im.width)), Image.LANCZOS)


def splash():
    k = 2
    size = (640 * k, 400 * k)
    page = Image.new("RGBA", size, NIGHT)
    pen = ImageDraw.Draw(page)
    for y in range(14 * k, size[1], 28 * k):
        for x in range(14 * k, size[0], 28 * k):
            pen.ellipse([x - 1.6 * k, y - 1.6 * k, x + 1.6 * k, y + 1.6 * k], fill=DEEP)
    page.alpha_composite(logo(290 * k), (34 * k, 40 * k))
    for name, wide, turn, at in (("kiwi", 118, 7, (478, 48)), ("lavender", 232, 4, (386, 116)), ("rose", 132, -6, (334, 236))):
        page.alpha_composite(sticker(name, wide * k, 7 * k, turn, 3 * k), (at[0] * k - 12 * k, at[1] * k))
    font = lambda kind, s: ImageFont.truetype(str(ROOT / f"assets/fonts/neko-maru/NekoMaru-{kind}.ttf"), s * k)
    pen.text((40 * k, 300 * k), "Котики переезжают", font=font("Bold", 24), fill=WORD)
    pen.text((40 * k, 332 * k), "Ещё чуть-чуть, и можно играть", font=font("Medium", 16), fill=SOFT)
    page.convert("RGB").resize((640, 400), Image.LANCZOS).save(OUT / "splash.png", optimize=True)


OUT.mkdir(exist_ok=True)
icon()
splash()
