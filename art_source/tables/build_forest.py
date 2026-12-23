"""The clearing where one plays on the second island: moss instead of the plaid, a big mushroom instead of the lamp, a mug and a log.

blender --background --factory-startup --python build_forest.py -- <forest.glb> [preview.png]

The box stands at 0 and belongs to the game. Cats wait on the moss beside it, so between -5.6 and 5.6 the ground is flat and nothing stands
there but the things of `assets/content/table.json`. `post<N>_...` are mushrooms that grow in the cells of the box: every one is built around 0.
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector, noise

sys.path.append(str(Path(__file__).resolve().parents[1]))
from kit import *  # noqa: E402, F403
from touch import crossings  # noqa: E402

target, *rest = sys.argv[sys.argv.index("--") + 1 :]
scene = empty_scene()
random.seed(5)
R = Matrix.Rotation
LOW = -0.42  # the height of the moss, the same as `CLOTH` in the game


def height(x, z):
    """Flat where cats lie, soft hills farther away."""
    side = smooth(5.7, 8.2, abs(x))
    back = smooth(-3.35, -6.2, z)
    front = smooth(3.9, 5.6, z)
    far = max(side, back, front)
    wave = noise.noise(Vector((x * 0.42, z * 0.42, 3.0))) * 0.5 + 0.5
    return LOW + far * (0.16 + 0.62 * wave) + 0.75 * smooth(-4.6, -8.5, z)


def on(x, z, up=0.0):
    return x, height(x, z) + up, z


def at(x, z, up=0.0, yaw=0.0):
    return Matrix.Translation(g(*on(x, z, up))) @ R(yaw, 4, "Z")


grid("ground", 150, 110, lambda u, v: g(-12 + 24 * u, height(-12 + 24 * u, 6.2 - 16.2 * v), 6.2 - 16.2 * v), lambda u, v: (24 * u, 16.2 * v), "moss")


# ---------------------------------------------------------------- the mushroom that shines instead of a lamp
def cap(name, m, wide, tall, up, mat, under, sides=40):
    """A thick soft hat: `up` is the height of its edge."""
    line = [(0.0, up + 0.10 * tall), (0.55 * wide, up + 0.05 * tall), (0.93 * wide, up - 0.02 * tall), (wide, up + 0.10 * tall), (0.95 * wide, up + 0.36 * tall), (0.72 * wide, up + 0.72 * tall), (0.38 * wide, up + 0.95 * tall), (0.0, up + 1.02 * tall)]
    n = 3
    placed(lathe(f"{name}_gills", line[:n], under, sides), m)
    placed(lathe(f"{name}_hat", line[n - 1 :], mat, sides), m)


def dots(name, m, wide, tall, up, mat, count, size, seed):
    """Pale spots that lie on a hat."""
    rng = random.Random(seed)
    parts = []
    for k in range(count):
        a = k * 2.39996 + rng.uniform(-0.2, 0.2)
        v = (k + 0.6) / count
        tilt = 0.12 + 1.10 * math.sqrt(v)
        r, h = wide * math.sin(tilt) * 0.985, up + tall * (0.10 + 0.905 * math.cos(tilt) ** 0.86)
        s = size * rng.uniform(0.7, 1.2) * (1.15 - 0.4 * v)
        n = Vector((math.sin(tilt) * math.cos(a) / wide, math.cos(tilt) / tall, math.sin(tilt) * math.sin(a) / wide)).normalized()
        o = fuse("dot", [ball((0, 0, 0), (s, s * 0.34, s * rng.uniform(0.8, 1.0)))], s * 0.20, mat, (0, 1), 1, 150)
        turn = Vector((0, 0, 1)).rotation_difference(g(*n)).to_matrix().to_4x4()
        parts.append(placed(o, m @ Matrix.Translation(g(r * math.cos(a), h, r * math.sin(a))) @ turn))
    join(f"{name}_dots", parts)


def stem(name, m, wide, tall, mat, sides=28):
    line = [(1.45 * wide, 0.0), (1.50 * wide, 0.05 * tall), (1.22 * wide, 0.20 * tall), (0.96 * wide, 0.48 * tall), (0.90 * wide, 0.80 * tall), (1.04 * wide, tall)]
    placed(lathe(f"{name}_stem", line, mat, sides), m)


m = at(-3.15, -3.20, -0.03)
stem("lamp", m, 0.235, 0.98, "lamp_stem")
cap("lamp", m, 0.98, 0.86, 0.92, "lamp_hat", "lamp_gills", 56)
dots("lamp", m, 0.98, 0.86, 0.92, "lamp_dots", 17, 0.125, 3)
skirt = [(0.225, 0.70), (0.36, 0.63), (0.40, 0.55), (0.375, 0.56), (0.32, 0.64), (0.22, 0.69)]
placed(lathe("lamp_skirt", skirt, "lamp_stem", 40), m)
for i, (x, z, tall, wide, lean) in enumerate([(-4.18, -3.62, 0.52, 0.30, 0.16), (-2.22, -3.66, 0.40, 0.24, -0.14), (-2.15, -4.45, 0.62, 0.33, 0.05)]):
    m = at(x, z, -0.02) @ R(lean, 4, "Y")
    stem(f"small{i}", m, 0.075 + 0.05 * wide, tall, "lamp_stem", 18)
    cap(f"small{i}", m, wide, wide * 0.86, tall * 0.95, "lamp_hat", "lamp_gills", 30)
    dots(f"small{i}", m, wide, wide * 0.86, tall * 0.95, "lamp_dots", 8, 0.050, 20 + i)

# ---------------------------------------------------------------- the mug that is always there, here of enamel
m = Matrix.Translation(g(-4.85, LOW, -1.55))
placed(lathe("mug_cup", [(0.0, 0.0), (0.50, 0.0), (0.555, 0.04), (0.565, 0.30), (0.570, 0.90), (0.555, 0.90), (0.535, 0.30), (0.50, 0.12), (0.0, 0.10)], "enamel", 56), m)
placed(lathe("mug_rim", [(0.553, 0.895), (0.590, 0.900), (0.604, 0.925), (0.590, 0.950), (0.553, 0.945)], "enamel_rim", 56), m)
placed(lathe("mug_band", [(0.572, 0.17), (0.578, 0.18), (0.579, 0.25), (0.573, 0.26)], "enamel_rim", 56), m)
placed(lathe("mug_cocoa", [(0.545, 0.760), (0.40, 0.764), (0.0, 0.766)], "cocoa", 40), m)
handle = bezier([g(-0.52, 0.76, 0.10), g(-1.08, 0.80, 0.20), g(-1.10, 0.16, 0.20), g(-0.53, 0.26, 0.10)], 26)
v, uv, f = tube(handle, lambda u: 0.066, 14)
placed(add("mug_handle", v, f, "enamel_rim", uv, True), m)

# ---------------------------------------------------------------- the log, with its own small garden
yaw = 0.20
m = Matrix.Translation(g(4.95, LOW - 0.05, -2.55)) @ R(yaw, 4, "Z")
long, thick = 1.42, 0.44
line = [(thick * 0.94, -long), (thick * 1.02, -long + 0.10), (thick * 0.98, -0.5), (thick * 1.03, 0.2), (thick * 0.99, 0.9), (thick * 1.03, long - 0.08), (thick * 0.95, long)]
lie = R(math.pi / 2, 4, "Y") @ Matrix.Identity(4)
stand = m @ Matrix.Translation(g(0, thick, 0))


def lying(name, outline, mat, sides=40):
    """Like `lathe`, only it lies along x."""
    whole = [Vector(p) for p in outline]
    path_, total = follow(outline, 0)
    n = len(outline) * 5
    o = grid(name, sides, n, lambda u, v: Vector((path_(v * total).y, path_(v * total).x * math.cos(2 * math.pi * u) * -1, path_(v * total).x * math.sin(-2 * math.pi * u))), lambda u, v: (u, v), mat)
    return placed(o, stand)


lying("log_bark", line, "bark")
for side in (-1, 1):
    rings = [(0.0, 0.012), (0.10, 0.012), (0.115, 0.002), (0.13, 0.012), (0.23, 0.012), (0.245, 0.002), (0.26, 0.012), (0.34, 0.012), (0.355, 0.002), (0.37, 0.012), (thick * 0.945, 0.0)]
    pts = [(r, side * (long + h)) for r, h in rings]
    o = grid(f"log_end{side + 1}", 40, len(pts) - 1, lambda u, v: Vector((pts[round(v * (len(pts) - 1))][1], -side * pts[round(v * (len(pts) - 1))][0] * math.cos(2 * math.pi * u), pts[round(v * (len(pts) - 1))][0] * math.sin(2 * math.pi * u))), lambda u, v: (u, v), "cut")
    placed(o, stand)
rng = random.Random(9)
balls = [ball((-0.75 + 0.17 * k, thick * 0.96 + rng.uniform(-0.01, 0.03), rng.uniform(-0.14, 0.12)), (rng.uniform(0.17, 0.26), rng.uniform(0.050, 0.085), rng.uniform(0.17, 0.26))) for k in range(10)]
placed(fuse("log_moss", balls, 0.022, "moss_b", (0.012, 9), 4, 2200), stand)
for i, (x, tall, wide) in enumerate([(-0.42, 0.24, 0.15), (-0.14, 0.32, 0.18), (0.16, 0.20, 0.13)]):
    q = stand @ Matrix.Translation(g(x, thick * 0.99, 0.02 - 0.05 * i))
    stem(f"log_mush{i}", q, 0.045, tall, "stem", 14)
    cap(f"log_mush{i}", q, wide, wide * 0.72, tall * 0.94, "hat_b", "gills", 22)
stub = bezier([g(0.86, thick * 0.8, 0.16), g(0.92, thick * 1.25, 0.24), g(1.06, thick * 1.55, 0.27)], 8)
v, uv, f = tube(stub, lambda u: 0.105 - 0.035 * u, 12)
placed(add("log_stub", v, f, "bark", uv, True), stand)

# ---------------------------------------------------------------- the edge of the forest
for i, (x, z, r) in enumerate([(-7.1, -4.7, 0.62), (-5.0, -6.0, 0.50), (-0.85, -5.35, 0.56), (1.75, -6.3, 0.48), (3.55, -5.2, 0.52), (7.35, -4.6, 0.66)]):
    rng = random.Random(40 + i)
    foot = height(x, z)
    balls = [ball((x, foot + 0.35 + 0.55 * k, z), (r * (1.0 - 0.03 * k), 0.62, r * (1.0 - 0.03 * k))) for k in range(8)]
    for k in range(7):
        a = k * 0.898 + rng.uniform(-0.25, 0.25)
        for j in range(5):
            far, bend = r * (0.70 + 0.30 * j), a + 0.10 * j * (-1) ** k
            px, pz = x + far * math.cos(bend), z + far * math.sin(bend)
            thick_ = 0.30 - 0.045 * j
            balls.append(ball((px, height(px, pz) + 0.20 - 0.085 * j, pz), (thick_, thick_ * 0.80, thick_)))
    fuse(f"trunk{i}", balls, 0.055, "trunk", (0.018, 4), 7, 2800)
    skirt_ = [ball((x + r * 1.35 * math.cos(b), height(x + r * 1.35 * math.cos(b), z + r * 1.35 * math.sin(b)) + 0.02, z + r * 1.35 * math.sin(b)), (rng.uniform(0.24, 0.40), rng.uniform(0.09, 0.16), rng.uniform(0.22, 0.34))) for b in (0.45 + 0.9 * q + rng.uniform(-0.2, 0.2) for q in range(7))]
    fuse(f"trunk{i}_moss", skirt_, 0.030, "moss_b" if i % 2 else "moss_c", (0.010, 10), 4, 1600)


def heap(name, x, z, size, mat, seed):
    """A cushion of moss."""
    rng = random.Random(seed)
    balls = [ball((x + rng.uniform(-0.7, 0.7) * size, height(x, z) + 0.06 * size, z + rng.uniform(-0.45, 0.45) * size), (size * rng.uniform(0.40, 0.62), size * rng.uniform(0.24, 0.40), size * rng.uniform(0.36, 0.54))) for _ in range(6)]
    return fuse(name, balls, 0.030 + 0.016 * size, mat, (0.02 * size, 6 / size), 4, 1100)


for i, (x, z, size, mat) in enumerate([(-6.35, -3.35, 0.62, "moss_b"), (-1.15, -3.95, 0.46, "moss_c"), (0.55, -4.25, 0.66, "moss_b"), (2.45, -3.95, 0.50, "moss_c"), (6.75, -2.75, 0.62, "moss_b"), (-6.55, -0.60, 0.55, "moss_c"), (6.55, 0.20, 0.52, "moss_c"), (-6.35, 2.15, 0.60, "moss_b"), (6.45, 2.35, 0.62, "moss_b"), (4.05, -4.05, 0.42, "moss_c")]):
    heap(f"heap{i}", x, z, size, mat, 70 + i)


def pebble(i, x, z, size):
    o = fuse(f"pebble{i}", [ball((0, 0, 0), (size, size * 0.62, size * 0.8), i)], size * 0.16, "stone", (0, 1), 2, 300)
    placed(o, at(x, z, size * 0.28))


for i, (x, z, size) in enumerate([(-1.75, -3.35, 0.15), (-1.45, -3.20, 0.085), (1.35, -3.55, 0.17), (1.68, -3.35, 0.10), (3.05, -3.30, 0.12), (6.05, 1.15, 0.16), (-6.05, 0.75, 0.15), (-5.95, 1.10, 0.09), (6.02, -0.95, 0.12)]):
    pebble(i, x, z, size)


def bloom(where, tall, size, petals_mat, seed):
    """Little flowers with five round petals."""
    rng = random.Random(seed)
    parts = []
    for x, z in where:
        foot = Vector(g(*on(x, z, -0.01)))
        h = tall * rng.uniform(0.75, 1.25)
        tip = foot + g(rng.uniform(-0.03, 0.03), h, rng.uniform(-0.02, 0.03))
        parts.append((*tube(bezier([foot, foot + g(0.01, h * 0.6, 0), tip], 6), lambda u: 0.009, 5), Matrix(), "stalk"))
        face = Matrix.Translation(tip) @ R(rng.uniform(-0.5, 0.1), 4, "X") @ R(rng.uniform(0, 6), 4, "Z")
        for k in range(5):
            a = 2 * math.pi * k / 5
            c = Vector((math.cos(a), math.sin(a), 0)) * size * 0.62
            ring = [c + Vector((math.cos(t), math.sin(t), 0)) * size * 0.46 + Vector((0, 0, 0.10 * size)) for t in (2 * math.pi * j / 10 for j in range(10))]
            parts.append(([c + Vector((0, 0, 0.02 * size)), *ring], [(0, 0.5)] * 11, [(0, j + 1, (j + 1) % 10 + 1) for j in range(10)], face, petals_mat))
        v, uv, f = tube([Vector((0, 0, 0)), Vector((0, 0, 0.12 * size)), Vector((0, 0, 0.26 * size))], lambda u: size * 0.27 * math.cos(u * 1.3), 9)
        parts.append((v, uv, f, face, "middle"))
    return parts


rng = random.Random(77)
spots = []
for cx, cz, many in [(-6.0, -2.55, 5), (-1.6, -4.0, 4), (0.1, -3.55, 5), (2.9, -3.85, 4), (6.2, -1.7, 5), (-6.1, 1.45, 5), (6.15, 1.75, 5), (-6.0, 3.0, 4), (6.0, 3.2, 4)]:
    spots.append([(cx + rng.uniform(-0.42, 0.42), cz + rng.uniform(-0.28, 0.28)) for _ in range(many)])
bunch("flowers", Vector((0, 0, 0)), [p for i, s in enumerate(spots) for p in bloom(s, 0.26, 0.085, ("petal_a", "petal_b")[i % 2], i)])


# ---------------------------------------------------------------- ferns
def frond(length, width, droop, pairs, seed):
    """One feather of a fern along +Z of the game, its face up."""
    rng = random.Random(seed)
    spine = lambda v: Vector((0.05 * math.sin(v * 3 + seed) * length, 0.30 * length * math.sin(v * 2.0) - droop * v * v, v * length))  # noqa: E731
    line = [g(*spine(k / 20)) for k in range(21)]
    verts, uvs, faces = tube(line, lambda u: 0.022 * (1 - 0.75 * u), 6)
    uvs = [(0.0, 0.5)] * len(verts)
    for k in range(pairs):
        v = 0.10 + 0.88 * k / (pairs - 1)
        half = width * 0.5 * math.sin(math.pi * min(0.12 + 0.88 * v, 1) ** 0.80) ** 0.75 + 0.02
        root, ahead = spine(v), (spine(min(v + 0.02, 1)) - spine(max(v - 0.02, 0))).normalized()
        for side in (-1, 1):
            out = (Vector((side, -0.16, 0)) + ahead * 0.42).normalized()
            up = Vector((0, 1, 0))
            across = out.cross(up).normalized()
            broad = length * 0.92 / pairs * 0.62
            start = len(verts)
            for j in range(6):
                t = j / 5
                w = broad * math.sin(math.pi * (0.16 + 0.84 * t)) ** 0.7 if j < 5 else 0.0
                mid = root + out * half * t + up * (0.05 * half * math.sin(t * 3) - 0.22 * half * t * t) + ahead * 0.10 * half * t * t
                for s in (-1, 0, 1):
                    verts.append(g(*(mid + across * s * w + up * abs(s) * w * 0.22)))
                    uvs.append((s, t))
            for j in range(5):
                a = start + j * 3
                for s in (0, 1):
                    quad = (a + s, a + s + 1, a + s + 4, a + s + 3)
                    faces.append(quad if side > 0 else tuple(reversed(quad)))
    return verts, uvs, faces


def fern(name, x, z, up, size, count, start, spread, mats, seed):
    """Feathers out of one root, `start` and `spread` are the directions they take, in degrees."""
    rng = random.Random(seed)
    parts = []
    for k in range(count):
        a = math.radians(start + spread * (k / max(count - 1, 1) - 0.5) + rng.uniform(-7, 7))
        s = size * rng.uniform(0.80, 1.12)
        turn = R(a, 4, "Z") @ R(-rng.uniform(0.30, 0.62), 4, "X")
        # +Z of the game is -Y of Blender, so a turn about its Z leads the feather round
        parts.append((*frond(s, s * 0.42, s * 0.36, 13, seed * 7 + k), turn, mats[k % len(mats)]))
    root = Vector(g(x, (height(x, z) if up is None else up), z))
    return bunch(name, root, [(v, uv, f, Matrix.Translation(root) @ t, m) for v, uv, f, t, m in parts])


greens = ("fern_a", "fern_b")
fern("fern0", -6.25, -2.25, None, 1.45, 7, 20, 230, greens, 1)
fern("fern1", 6.75, -1.35, None, 1.35, 7, -30, 230, greens, 2)
fern("fern2", -0.35, -4.35, None, 1.15, 7, 0, 300, greens, 3)
fern("fern3", 2.75, -4.55, None, 1.25, 7, 10, 300, greens, 4)
# close to the lens they only look in from the corners
fern("near0", -7.2, 3.3, 1.45, 2.5, 4, 108, 70, greens, 5)
fern("near1", -7.1, 4.3, 1.75, 2.2, 3, 138, 46, greens, 6)
fern("near2", 7.2, 3.4, 1.45, 2.4, 4, -112, 70, greens, 7)
fern("near3", 7.0, 4.3, 1.70, 2.0, 3, -140, 40, greens, 8)

# ---------------------------------------------------------------- fallen leaves: so flat that a cat may lie on them
def fallen(where, size, mats, seed):
    rng = random.Random(seed)
    parts = []
    rim = []
    for k in range(5):
        a = math.radians(90 + (k - 2) * 58)
        long = (0.72, 0.95, 1.0, 0.95, 0.72)[k]
        rim += [(math.cos(a - 0.34) * long * 0.60, math.sin(a - 0.34) * long * 0.60), (math.cos(a - 0.10) * long * 0.86, math.sin(a - 0.10) * long * 0.86), (math.cos(a) * long, math.sin(a) * long), (math.cos(a + 0.10) * long * 0.86, math.sin(a + 0.10) * long * 0.86), (math.cos(a + 0.34) * long * 0.60, math.sin(a + 0.34) * long * 0.60)]
        if k < 4:
            b = math.radians(90 + (k - 1.5) * 58)
            rim.append((math.cos(b) * 0.36, math.sin(b) * 0.36))
    rim += [(-0.10, -0.26), (0.10, -0.26)]
    n = len(rim)
    for x, z in where:
        s = size * rng.uniform(0.75, 1.2)
        bend = rng.uniform(0.02, 0.06)
        verts = [Vector((0, 0, 0.012))] + [Vector((px * s, py * s, 0.010 + bend * s * (px * px + py * py))) for px, py in rim]
        uvs = [(0.0, 0.3)] + [(px, 0.3 + 0.6 * py) for px, py in rim]
        turn = Matrix.Translation(g(*on(x, z))) @ R(rng.uniform(0, 6.283), 4, "Z")
        parts.append((verts, uvs, [(0, i + 1, (i + 1) % n + 1) for i in range(n)], turn, rng.choice(mats)))
    return parts


rng = random.Random(15)
where = [(-5.75, 2.75), (-3.0, 3.35), (5.35, 3.05), (3.35, 3.40), (-5.35, -0.35), (5.55, -0.65), (0.75, -3.05), (-1.95, -2.80), (3.55, -2.75), (-0.55, -3.25), (5.75, 1.35), (-5.7, 0.35), (2.2, -3.6), (-3.6, -2.55)]
bunch("fallen", Vector((0, 0, 0)), fallen(where, 0.215, ("leaf_a", "leaf_b", "leaf_c"), 4))


# ---------------------------------------------------------------- mushrooms for the cells of the box; a neighbour begins half a cell away
def patch(name):
    balls = [ball((0.13 * math.cos(a), 0.0, 0.13 * math.sin(a)), (0.25, 0.055, 0.25)) for a in (k * 2.1 for k in range(3))]
    fuse(f"{name}_patch", balls, 0.020, "moss_b", (0.006, 16), 3, 700)


O = Matrix.Identity(4)
patch("post0")
stem("post0", O, 0.105, 0.36, "stem", 24)
cap("post0", O, 0.345, 0.30, 0.33, "hat_a", "gills", 40)
patch("post1")
stem("post1", O, 0.088, 0.38, "stem", 24)
cap("post1", O, 0.325, 0.29, 0.35, "hat_c", "gills", 40)
dots("post1", O, 0.325, 0.29, 0.35, "dots", 10, 0.046, 8)
patch("post2")
for i, (x, z, tall, wide) in enumerate([(-0.12, 0.06, 0.40, 0.205), (0.15, 0.12, 0.28, 0.165), (0.07, -0.16, 0.33, 0.175)]):
    q = Matrix.Translation(g(x, 0, z)) @ R(-x * 0.7, 4, "Y")
    stem(f"post2_{i}", q, 0.050, tall, "stem", 16)
    cap(f"post2_{i}", q, wide, wide * 0.78, tall * 0.94, "hat_b", "gills", 26)

# ---------------------------------------------------------------- points for the game
def mark(name, x, y, z):
    o = bpy.data.objects.new(name, None)
    o.location = g(x, y, z)
    scene.collection.objects.link(o)


mark("steam", -4.85, LOW, -1.55)


# ---------------------------------------------------------------- checks, soft shadows, the file
def thing(name):
    """Plants may touch each other, things may not; a post belongs to the box."""
    head = name.split(".")[0].split("_")[0]
    if head in ("ground", "flowers", "fallen") or head.startswith(("fern", "near", "heap", "trunk", "post")):
        return None
    return head


meshes = [o for o in scene.objects if o.type == "MESH"]
if problems := crossings(meshes, thing):
    print("\n".join(problems))
    raise SystemExit(1)
posts = [o for o in meshes if o.name.startswith("post")]
near = [o for o in meshes if o.name.startswith("near")]
for o in meshes:
    prepare(o)
for o in posts + near:  # they are somewhere else in the game
    o.hide_render = True
bake_shadows([o for o in meshes if o not in posts and o not in near], 0.75)
for o in meshes:
    o.hide_render = o not in posts
for k in ("post0", "post1", "post2"):
    one = [o for o in posts if o.name.startswith(k)]
    for o in posts:
        o.hide_render = o not in one
    bake_shadows(one, 0.45)
for o in meshes:
    o.hide_render = False
for o in near:
    soften(o, lambda v: 1.0)
for o in meshes:
    if o.name.startswith(("flowers", "fern")):
        soften(o, lambda v: 0.60 + 0.40 * v)
export(target, meshes, "FOREST")
if rest:
    for o in near:
        o.hide_render = True
    for i, k in enumerate(("post0", "post1", "post2")):
        for o in posts:
            if o.name.startswith(k):
                o.matrix_world = Matrix.Translation(g(-1.5 + 1.5 * i, 0, 0.5)) @ o.matrix_world
    colours = {"moss_b": "6F9A3E", "moss_c": "8DB24E", "moss": "7FA548", "lamp_hat": "E8603C", "lamp_dots": "FFF0D0", "lamp_stem": "F3E3C4", "lamp_gills": "F3D9AE", "enamel_rim": "3E6E60", "enamel": "F3EBDA", "cocoa": "4A2618", "bark": "7A5A44", "cut": "E2BC86", "trunk": "5A4438", "stone": "B4B0A8", "petal_a": "FFFFFF", "petal_b": "E4C8FF", "middle": "FFC63F", "stalk": "6A9A4A", "fern_a": "4F8A3E", "fern_b": "6FA244", "leaf_a": "E9803A", "leaf_b": "F2B544", "leaf_c": "D9553C", "hat_a": "B87444", "hat_b": "E8A64E", "hat_c": "DE4F3C", "dots": "FFF6E4", "stem": "F6E8CC", "gills": "EBD2A8"}
    preview(rest[0], (0, 0.1, 0.2), 52, 13.5, colours, (-4, 7, -1), 900)
