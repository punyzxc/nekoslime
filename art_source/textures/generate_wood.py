"""Original walnut plank atlas (8 planks, periodic along the fibre). No third-party images.

Run: blender --background --factory-startup --python art_source/textures/generate_wood.py -- <out_dir>
wood_albedo.png  sRGB colour | wood_surface.png  R,G = normal xy, B = roughness
"""
import os
import struct
import sys
import zlib

import numpy as np

W, H, ROWS = 2048, 256, 8


def png(path, a):
    a = (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)
    h, w, _ = a.shape
    raw = np.concatenate([np.zeros((h, 1), np.uint8), a.reshape(h, -1)], 1).tobytes()

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def noise(rng, sx, sy):
    """Band-limited periodic noise, feature size sx along and sy across the fibre, in pixels."""
    f = np.fft.rfft2(rng.standard_normal((H, W)))
    ky, kx = np.fft.fftfreq(H)[:, None], np.fft.rfftfreq(W)[None]
    n = np.fft.irfft2(f * np.exp(-((kx * sx) ** 2 + (ky * sy) ** 2) * 9.87), s=(H, W))
    return (n - n.mean()) / n.std()


def plank(seed):
    r = np.random.default_rng(seed)
    y = (np.arange(H)[:, None] / H - 0.5) + 0.035 * noise(r, 900, 260) + 0.006 * noise(r, 220, 60)
    depth = r.uniform(0.10, 0.55) + 0.05 * noise(r, 1100, 400)
    rad = np.hypot(y - r.uniform(-0.5, 0.5), depth)
    t = (rad * r.uniform(13, 19) + 0.10 * noise(r, 300, 14)) % 1.0
    ring = np.where(t < 0.86, (t / 0.86) ** 2.6, 1 - (t - 0.86) / 0.14)
    fibre = 0.6 * noise(r, 170, 1.6) + 0.4 * noise(r, 60, 1.0)
    pores = np.clip(noise(r, 26, 0.9) - 1.75, 0, 1) * (0.5 + 0.5 * (1 - ring))
    cloud = noise(r, 700, 90)
    k = 0.44 + 0.30 * (0.5 - ring) + 0.055 * fibre + 0.07 * cloud - 0.45 * pores + r.uniform(-0.05, 0.05)
    k = np.clip(k, 0, 1)[..., None]
    dark, mid, light = (np.array(c) / 255 for c in ((62, 40, 31), (120, 87, 71), (176, 132, 100)))
    col = np.where(k < 0.5, dark + (mid - dark) * k * 2, mid + (light - mid) * (k - 0.5) * 2)
    height = -0.9 * pores - 0.10 * ring + 0.05 * fibre
    return col, height, np.clip(0.50 + 0.10 * ring + 0.25 * pores + 0.02 * fibre, 0, 1)


def main():
    out = sys.argv[sys.argv.index("--") + 1]
    os.makedirs(out, exist_ok=True)
    c, h, r = zip(*(plank(41 + 7 * i) for i in range(ROWS)))
    gx = np.concatenate([np.roll(a, -1, 1) - np.roll(a, 1, 1) for a in h])
    gy = np.concatenate([np.gradient(a, axis=0) * 2 for a in h])
    png(os.path.join(out, "wood_albedo.png"), np.concatenate(c))
    png(os.path.join(out, "wood_surface.png"), np.stack([0.5 - gx * 0.5, 0.5 - gy * 0.5, np.concatenate(r)], -1))
    print("WOOD ok")


main()
