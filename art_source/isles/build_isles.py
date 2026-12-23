"""The map of the little world: islands that float over clouds. The first one has a house with ears, the others still sleep in the mist.

blender --background --factory-startup --python build_isles.py -- <isles.glb> [<start of preview names> home world ...]

A new island is one `Island` with things on it; every part is named `<island>_<thing>`, so the whole island floats together.
An island with levels calls `way`: it lays a stone and a seat for every level and leaves points `<island>_stop_NN` and `<island>_seat_NN` for the game.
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
random.seed(11)
R = Matrix.Rotation


# ---------------------------------------------------------------- the ground of an island
class Island:
    """`at`: the middle of its lawn. Points on it are measured from there."""

    def __init__(self, name, at, radius, deep, seed, mats, faces, flat=(), hills=0.05):
        self.name, self.at, self.radius, self.seed, self.flat, self.hills = name, at, radius, seed, flat, hills
        rock, moss = mats
        rng = random.Random(seed)
        balls = [ball((at[0], at[1] - 0.20 * radius, at[2]), (radius * 0.93, radius * 0.17, radius * 0.93))]
        for i in range(34):
            a, far = i * 2.39996 + rng.uniform(-0.3, 0.3), math.sqrt((i + 0.4) / 34)
            r = self.edge(a) * 0.86 * far
            long = deep * (1 - far**1.6) * rng.uniform(0.66, 1.05) + 0.20 * radius * rng.uniform(0.7, 1.4)
            wide = radius * rng.uniform(0.17, 0.27) * (1.15 - 0.35 * far)
            balls.append(ball((at[0] + r * math.cos(a), at[1] - 0.17 * radius, at[2] + r * math.sin(a)), (wide, long, wide), rng.uniform(0, 3), 0.62))
        fuse(f"{name}_rock", balls, radius * 0.026, rock, (radius * 0.075, 3.4 / radius), 3, faces)

        def lawn(u, v):
            a = 2 * math.pi * u
            rim = self.edge(a)
            if v <= 0.78:
                r = rim * (v / 0.78)
                return g(at[0] + r * math.cos(a), at[1] + self.height(r * math.cos(a), r * math.sin(a)), at[2] + r * math.sin(a))
            # over the edge the moss bends down and hangs in soft tongues
            t = (v - 0.78) / 0.22
            tongue = radius * (0.07 + 0.15 * max(noise.noise(Vector((math.cos(a) * 4.2, math.sin(a) * 4.2, seed))) + 0.25, 0))
            r = rim + radius * 0.045 * math.sin(math.pi * min(t * 1.25, 1)) - radius * 0.05 * t
            top = self.height(rim * math.cos(a), rim * math.sin(a))
            return g(at[0] + r * math.cos(a), at[1] + top - tongue * t**1.15, at[2] + r * math.sin(a))

        fine = 1 if faces > 6000 else 0.55
        grid(f"{name}_moss", int(150 * fine), int(42 * fine), lawn, lambda u, v: (u * 4 * radius, v * radius), moss, True)

    def edge(self, a):
        c, s = math.cos(a), math.sin(a)
        return self.radius * (1 + 0.13 * noise.noise(Vector((c * 1.3, s * 1.3, self.seed * 3.7))) + 0.05 * noise.noise(Vector((c * 3.6, s * 3.6, self.seed))))

    def height(self, x, z):
        far = math.hypot(x, z) / self.edge(math.atan2(z, x))
        h = self.hills * (noise.noise(Vector((x * 1.7, z * 1.7, self.seed))) + 0.5) - 0.07 * self.radius * far**4
        for fx, fz, r, level in self.flat:  # places where something will stand
            h += (level - h) * smooth(r * 1.45, r, math.hypot(x - fx, z - fz))
        return h

    def on(self, x, z, up=0.0):
        """A point of the lawn as the game sees it."""
        return self.at[0] + x, self.at[1] + self.height(x, z) + up, self.at[2] + z

    def near_edge(self, angle, share):
        a = math.radians(angle)
        r = self.edge(a) * share
        return r * math.cos(a), r * math.sin(a)


def join(name, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.join()
    objects[0].name = name
    return objects[0]


def placed(o, matrix):
    """Turns and moves a thing that was built around the origin."""
    o.matrix_world = matrix @ o.matrix_world
    use(o)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return o


def lathe(name, line, mat, sides=28):
    """A round thing from its outline of (radius, height), bottom to top."""
    at, whole = follow(line, 0)
    n = max(len(line) * 5, 14)
    return grid(name, sides, n, lambda u, v: g(at(v * whole).x * math.cos(-2 * math.pi * u), at(v * whole).y, at(v * whole).x * math.sin(-2 * math.pi * u)), lambda u, v: (u, v), mat)


# ---------------------------------------------------------------- things for islands
def house(isle, x, z, yaw):
    """A cottage whose roof has two ears."""
    w, d, h, up = 0.66, 0.46, 0.60, 0.52  # half width, half depth, walls, roof
    parts = {k: [] for k in ("wall", "wood", "roof_a", "roof_b", "light", "stone", "door")}

    def box(kind, size, at, soft=0.02, turn=0.0, lean=0.0):
        o = slab(kind, size, (0, 0, 0), kind, soft)
        parts[kind].append(placed(o, Matrix.Translation(g(*at)) @ R(turn, 4, "Z") @ R(lean, 4, "X")))
        return parts[kind][-1]

    box("stone", (2 * w + 0.10, 0.14, 2 * d + 0.10), (0, 0.03, 0), 0.04)
    box("wall", (2 * w, h, 2 * d), (0, 0.08 + h / 2, 0), 0.05)
    # gables under both ends of the roof
    top = 0.08 + h
    for s in (-1, 1):
        verts = [g(s * (w - 0.04) + e * 0.03, top - 0.02 + y, zz) for e in (-1, 1) for y, zz in ((0, -d + 0.02), (0, d - 0.02), (up - 0.03, 0))]
        parts["wall"].append(add("gable", verts, [(0, 1, 2), (5, 4, 3), (0, 3, 4, 1), (1, 4, 5, 2), (2, 5, 3, 0)], "wall", smooth=False))
    # the roof: rows of thick soft tiles, every row lies on the lower one
    over = 0.13
    slope = math.atan2(up, d)
    long = math.hypot(up, d) + over / math.cos(slope) * 0.8
    rows, columns = 6, 11
    for s in (-1, 1):
        for r in range(rows):
            for c in range(columns + r % 2):
                down = long * (r + 0.5) / rows
                xx = (-(w + over) + 2 * (w + over) * (c + 0.5 * (1 - r % 2)) / columns)
                wide = 2 * (w + over) / columns
                if r % 2 and c in (0, columns):  # half tiles at the ends
                    xx += wide * (0.25 if c == 0 else -0.25)
                    wide *= 0.5
                kind = "roof_a" if random.random() < 0.6 else "roof_b"
                bump = random.uniform(-0.004, 0.006)
                at = (xx, top + up - down * math.sin(slope) + 0.035 + bump, s * down * math.cos(slope))
                box(kind, (wide * 0.97, 0.042, long / rows * 1.30), at, 0.018, 0, -s * (slope - 0.10))
    ridge = [g(-(w + over + 0.01) + 2 * (w + over + 0.01) * k / 12, top + up + 0.045 + 0.02 * math.cos(k / 12 * 2 * math.pi), 0) for k in range(13)]
    v, uv, f = tube(ridge, lambda u: 0.055, 10)
    parts["roof_a"].append(add("ridge", v, f, "roof_a", uv, True))
    for s in (-1, 1):
        ear = [ball((s * 0.50, top + up + 0.05, 0), (0.150, 0.075, 0.10)), ball((s * 0.53, top + up + 0.14, 0), (0.110, 0.10, 0.075)), ball((s * 0.565, top + up + 0.23, 0), (0.060, 0.085, 0.048))]
        parts["roof_b"].append(fuse("ear", ear, 0.016, "roof_b", (0, 1), 6, 900))
        inner = [ball((s * 0.535, top + up + 0.135, 0.066), (0.060, 0.080, 0.020))]
        parts["roof_a"].append(fuse("ear_in", inner, 0.010, "blush", (0, 1), 2, 300))
    # chimney behind the ridge
    box("stone", (0.17, 0.46, 0.17), (-0.30, top + up + 0.02, -0.17), 0.03)
    box("stone", (0.23, 0.06, 0.23), (-0.30, top + up + 0.26, -0.17), 0.025)

    def window(cx, cy, ww, hh, face, side=0.0):
        """In the front wall, or in a side wall when `side` is given."""
        m = Matrix.Translation(g(side * face, 0, 0)) @ R(side * math.pi / 2, 4, "Z") if side else Matrix.Translation(g(0, 0, face))
        made = []
        made.append(("light", slab("light", (ww, hh, 0.02), (cx, cy, 0.006), "light", 0.004)))
        t = 0.034
        for size, at in [((ww + 2 * t, t, 0.06), (cx, cy + hh / 2 + t / 2, 0.02)), ((ww + 0.12, t * 1.2, 0.10), (cx, cy - hh / 2 - t / 2, 0.03)), ((t, hh, 0.06), (cx - ww / 2 - t / 2, cy, 0.02)), ((t, hh, 0.06), (cx + ww / 2 + t / 2, cy, 0.02)), ((t * 0.55, hh, 0.035), (cx, cy, 0.02)), ((ww, t * 0.55, 0.035), (cx, cy + 0.02, 0.02))]:
            made.append(("wood", slab("wood", size, at, "wood", 0.010)))
        for kind, o in made:
            parts[kind].append(placed(o, m))

    window(-0.36, 0.42, 0.24, 0.26, d)
    window(0.36, 0.42, 0.24, 0.26, d)
    window(0.0, 0.42, 0.26, 0.26, w, 1.0)
    # the door with a round top and its step
    n = 12
    arch = [(-0.13, 0.08), (0.13, 0.08)] + [(0.13 * math.cos(math.pi * k / n), 0.40 + 0.13 * math.sin(math.pi * k / n)) for k in range(n + 1)]
    front = [g(a, b, d + 0.035) for a, b in arch]
    back = [g(a, b, d - 0.02) for a, b in arch]
    m = len(arch)
    faces = [tuple(range(m)), tuple(reversed(range(m, 2 * m)))] + [(i, i + m, (i + 1) % m + m, (i + 1) % m) for i in range(m)]
    parts["door"].append(add("door", front + back, faces, "door", smooth=False))
    frame = [g(a * 1.13, 0.08 + (b - 0.08) * 1.045, d + 0.03) for a, b in [arch[1], *arch[2:], arch[0]]]
    v, uv, f = tube(frame, lambda u: 0.024, 8)
    parts["wood"].append(add("door_frame", v, f, "wood", uv, True))
    parts["light"].append(fuse("knob", [ball((0.085, 0.30, d + 0.045), 0.016)], 0.006, "light", (0, 1), 1, 120))
    box("stone", (0.40, 0.07, 0.18), (0, 0.035, d + 0.13), 0.03)
    # a lamp over the door
    parts["light"].append(fuse("bulb", [ball((0, 0.60, d + 0.055), (0.030, 0.036, 0.030))], 0.008, "light", (0, 1), 1, 160))
    for s in (-1, 1):  # corner posts
        box("wood", (0.06, h, 0.06), (s * (w - 0.005), 0.08 + h / 2, d - 0.005), 0.018)
    box("wood", (2 * w + 0.04, 0.05, 0.05), (0, 0.08 + h - 0.02, d), 0.014)
    m = Matrix.Translation(g(*isle.on(x, z, -0.01))) @ R(yaw, 4, "Z")
    for kind, objects in parts.items():
        placed(join(f"{isle.name}_house_{kind}", objects), m)
    return m


RIM = [(0, 0, 0), (0.42, 0.06, 0.26), (0.54, 0.10, 0.60), (0.26, 0.15, 0.95), (-0.26, 0.15, 0.95), (-0.54, 0.10, 0.60), (-0.42, 0.06, 0.26)]
PETAL = ([g(*p) for p in [*RIM, (0, 0.02, 0.5)]], [(x * 1.8, z) for x, _, z in RIM] + [(0, 0.5)], [(i, (i + 1) % 7, 7) for i in range(7)])


def petals(where, size, mats, rng, spread=0.75):
    """Little petals at `where`: pairs of a point and the way it looks, both of Blender."""
    out = []
    for p, n in where:
        side = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1))).normalized()
        n = (n + side * spread).normalized()
        y = (side - n * side.dot(n)).normalized()
        k = size * rng.uniform(0.7, 1.25)
        out.append((*PETAL, Matrix.Translation(p) @ Matrix((y.cross(n), y, n)).transposed().to_4x4() @ Matrix.Scale(k, 4), rng.choice(mats)))
    return out


def blossom_tree(isle, x, z, tall, crown, mats, count):
    rng = random.Random(5)
    foot = Vector(g(*isle.on(x, z, -0.03)))
    top = foot + g(0.05, tall, 0.02)
    line = bezier([foot, foot + g(0.10, tall * 0.4, 0.04), foot + g(-0.06, tall * 0.7, 0), top], 16)
    parts = [(*tube(line, lambda u: 0.085 * (1 - 0.55 * u) + 0.05 * math.exp(-u * 14), 10), Matrix(), "bark")]
    heads = []
    for i in range(6):
        a = i * 2.4 + 0.4
        end = top + g(crown * 0.62 * math.cos(a), crown * (0.10 + 0.34 * (i % 3) / 2), crown * 0.55 * math.sin(a))
        start = line[10 + i % 5]
        parts.append((*tube(bezier([start, start.lerp(end, 0.5) + g(0, 0.10, 0), end], 9), lambda u: 0.036 * (1 - 0.6 * u), 7), Matrix(), "bark"))
        heads.append(end)
    bunch(f"{isle.name}_tree_trunk", foot, parts, False)
    heads.append(top + g(0, crown * 0.62, 0))
    balls = [ball((h.x, h.z, -h.y), (crown * rng.uniform(0.46, 0.60),) * 3) for h in heads]
    o = fuse(f"{isle.name}_tree_crown", balls, crown * 0.05, mats[0], (crown * 0.10, 4.2 / crown), 3, 5200)
    faces = [p for p in o.data.polygons]
    where = [(o.matrix_world @ p.center, p.normal.copy()) for p in rng.sample(faces, min(count, len(faces)))]
    # some have already fallen
    for _ in range(46):
        a, r = rng.uniform(0, 6.283), crown * 1.5 * math.sqrt(rng.random())
        px, pz = x + r * math.cos(a), z + r * math.sin(a)
        if math.hypot(px, pz) < isle.edge(math.atan2(pz, px)) * 0.9:
            where.append((g(*isle.on(px, pz, 0.012)), Vector((0, 0, 1))))
    bunch(f"{isle.name}_tree_petals", foot, petals(where, crown * 0.115, mats[1:], rng, 0.55))


def bush(isle, i, x, z, size, mat, ears=False):
    at = isle.on(x, z)
    rng = random.Random(i)
    if ears:  # somebody cuts this one with love
        balls = [ball((at[0], at[1] + size * 0.62, at[2]), (size * 0.95, size * 0.78, size * 0.80))]
        balls += [ball((at[0] + s * size * 0.56, at[1] + size * 1.32, at[2]), (size * 0.27, size * 0.42, size * 0.20), 0) for s in (-1, 1)]
        return fuse(f"{isle.name}_bush{i}", balls, size * 0.075, mat, (size * 0.10, 5 / size), 3, 1500)
    balls = [ball((at[0] + rng.uniform(-0.7, 0.7) * size, at[1] + size * rng.uniform(0.25, 0.5), at[2] + rng.uniform(-0.5, 0.5) * size), size * rng.uniform(0.5, 0.75)) for _ in range(5)]
    return fuse(f"{isle.name}_bush{i}", balls, size * 0.085, mat, (size * 0.18, 4 / size), 2, 1100)


def lantern(isle, i, x, z, tall=0.52):
    at = isle.on(x, z, -0.02)
    m = Matrix.Translation(g(*at))
    wood = [placed(lathe("post", [(0.050, 0.0), (0.040, 0.05), (0.020, 0.10), (0.018, tall - 0.08), (0.045, tall - 0.05), (0.060, tall - 0.035), (0.060, tall - 0.02), (0.0, tall - 0.02)], "iron", 14), m)]
    wood.append(placed(lathe("cap", [(0.0, tall + 0.105), (0.085, tall + 0.100), (0.070, tall + 0.130), (0.020, tall + 0.170), (0.0, tall + 0.185)], "iron", 14), m))
    join(f"{isle.name}_lantern{i}_post", wood)
    placed(lathe(f"{isle.name}_lantern{i}_glow", [(0.0, tall - 0.02), (0.042, tall - 0.01), (0.055, tall + 0.04), (0.045, tall + 0.095), (0.0, tall + 0.10)], "light", 14), m)


def fence(isle, name, start, end, share, mat):
    """Posts along the edge between two angles, with two soft rails."""
    steps = max(int(abs(end - start) / 9), 2)
    parts, tops = [], []
    for k in range(steps + 1):
        x, z = isle.near_edge(start + (end - start) * k / steps, share)
        at = isle.on(x, z, -0.03)
        o = placed(slab("post", (0.045, 0.25, 0.045), (0, 0.125, 0), mat, 0.014), Matrix.Translation(g(*at)) @ R(random.uniform(-0.3, 0.3), 4, "Z") @ R(random.uniform(-0.05, 0.05), 4, "X"))
        parts.append(o)
        tops.append(Vector(g(*at)))
    for up in (0.105, 0.185):
        rail = [a.lerp(b, t) + g(0, up, 0) for a, b in zip(tops, tops[1:]) for t in (0.0, 0.15, 0.5, 0.85)] + [tops[-1] + g(0, up, 0)]
        v, uv, f = tube(rail, lambda u: 0.014, 6)
        parts.append(add("rail", v, f, mat, uv, True))
    join(f"{isle.name}_fence{name}", parts)


def path(isle, points, width, mat):
    """Flat stones along a bend, big and small."""
    rng = random.Random(3)
    line = bezier([Vector((x, z)).to_3d() for x, z in points], 60)
    parts, last = [], None
    for p in line:
        if last is not None and (p - last).length < width * 0.62:
            continue
        last = p
        for s in (-1, 1):
            x, z = p.x + s * width * 0.30 + rng.uniform(-0.02, 0.02), p.y + rng.uniform(-0.03, 0.03) + s * 0.03
            if math.hypot(x, z) > isle.edge(math.atan2(z, x)) * 0.95:
                continue
            r = width * rng.uniform(0.23, 0.31)
            at = isle.on(x, z, 0.004)
            o = fuse("stone", [ball((0, 0, 0), (r, 0.030, r * rng.uniform(0.75, 0.95)), rng.uniform(0, 3))], r * 0.16, mat, (0, 1), 1, 220)
            parts.append(placed(o, Matrix.Translation(g(*at))))
    join(f"{isle.name}_path", parts)


def flowers(isle, count, mats, avoid):
    rng = random.Random(9)
    parts = []
    while len(parts) < count * 2:
        a, r = rng.uniform(0, 360), math.sqrt(rng.random()) * 0.90
        x, z = isle.near_edge(a, r)
        if any(math.hypot(x - ax, z - az) < ar for ax, az, ar in avoid):
            continue
        foot = Vector(g(*isle.on(x, z, -0.005)))
        tall = rng.uniform(0.05, 0.10)
        parts.append((*tube([foot, foot + g(0.005, tall * 0.5, 0), foot + g(0.0, tall, 0.004)], lambda u: 0.005, 4), Matrix(), "stem"))
        parts.append((*tube([foot + g(0, tall - 0.004, 0.004), foot + g(0, tall + 0.010, 0.006), foot + g(0, tall + 0.026, 0.008), foot + g(0, tall + 0.034, 0.009)], lambda u: 0.022 * math.sin(math.pi * (0.18 + 0.75 * u)), 7), Matrix(), rng.choice(mats)))
    bunch(f"{isle.name}_flowers", Vector(g(*isle.at)), parts, False)


def pine(isle, i, x, z, tall, mat, trunk, slim=0.74):
    at = isle.on(x, z, -0.03)
    line = [(0.0, 0.10)]
    for k in range(4):
        low, wide = 0.12 + 0.21 * k, 0.30 - 0.062 * k
        line += [(wide, low + 0.02), (wide * 0.94, low + 0.06), (wide * 0.42, low + 0.23)]
    line += [(0.0, 1.0)]
    placed(lathe(f"{isle.name}_pine{i}", [(r * tall * slim, h * tall) for r, h in line], mat, 22), Matrix.Translation(g(*at)))
    placed(lathe(f"{isle.name}_pine{i}_trunk", [(0.05 * tall, 0), (0.045 * tall, 0.14 * tall), (0, 0.15 * tall)], trunk, 10), Matrix.Translation(g(*at)))


def mushroom(isle, i, x, z, tall, foot, cap):
    m = Matrix.Translation(g(*isle.on(x, z, -0.02)))
    placed(lathe(f"{isle.name}_mush{i}_foot", [(0.16 * tall, 0), (0.13 * tall, 0.3 * tall), (0.10 * tall, 0.72 * tall), (0, 0.74 * tall)], foot, 14), m)
    placed(lathe(f"{isle.name}_mush{i}_cap", [(0.0, 0.66 * tall), (0.40 * tall, 0.60 * tall), (0.46 * tall, 0.66 * tall), (0.38 * tall, 0.88 * tall), (0.18 * tall, 1.02 * tall), (0, 1.06 * tall)], cap, 22), m)


# ---------------------------------------------------------------- the way of the levels
def mark(name, at):
    """A point without a shape: the game finds it in the model by its name."""
    o = bpy.data.objects.new(name, None)
    o.location = g(*at)
    scene.collection.objects.link(o)


def along(points, count):
    """Evenly spaced points of a soft bend through all `points` of (x, z)."""
    p = [Vector(q) for q in points]
    p = [2 * p[0] - p[1], *p, 2 * p[-1] - p[-2]]
    line = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for k in range(24):
            t = k / 24
            line.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3))
    line.append(p[-2])
    far = [0.0]
    for a, b in zip(line, line[1:]):
        far.append(far[-1] + (b - a).length)
    out, k = [], 0
    for i in range(count):
        d = far[-1] * i / (count - 1)
        while k < len(far) - 2 and far[k + 1] < d:
            k += 1
        out.append(line[k].lerp(line[k + 1], (d - far[k]) / max(far[k + 1] - far[k], 1e-6)))
    return out


SEAT = 0.40  # how far behind its stone a seat stands


def way(isle, points, count, stone, wood, pads, aside=None):
    """A stone to stand on for every level, small stones between them, and behind every stone a stump with a cushion where a cat will live.
    `aside`: where a seat stands from its stone, if not behind it. Returns the places that must stay free: (x, z, radius)."""
    rng = random.Random(21)
    between = 6
    line = along(points, (count - 1) * between + 1)
    stones, stumps, soft, taken = [], [], {}, []
    for i, p in enumerate(line):
        big = i % between == 0
        if i % between in (1, between - 1):
            continue  # it would melt into the big one
        r = 0.185 if big else rng.uniform(0.050, 0.070)
        x, z = (p.x, p.y) if big else (p.x + rng.uniform(-0.03, 0.03), p.y + rng.uniform(-0.03, 0.03))
        flat = 0.040 if big else 0.024
        o = fuse("stone", [ball((0, 0, 0), (r, flat, r * (0.90 if big else rng.uniform(0.75, 0.95))), 0 if big else rng.uniform(0, 3))], r * 0.15, stone, (0, 1), 1, 420 if big else 130)
        at = isle.on(x, z, 0.006)
        stones.append(placed(o, Matrix.Translation(g(*at))))
        taken.append((x, z, r + 0.07))
        if not big:
            continue
        n = i // between
        mark(f"{isle.name}_stop_{n:02}", (at[0], at[1] + flat - 0.004, at[2]))
        dx, dz = (aside or {}).get(n, (0, -SEAT))
        sx, sz = x + dx, z + dz
        foot = isle.on(sx, sz, -0.02)
        m = Matrix.Translation(g(*foot))
        tall = 0.15
        stumps.append(placed(lathe("stump", [(0.175, 0.0), (0.150, 0.03), (0.138, 0.08), (0.142, tall - 0.012), (0.132, tall), (0.0, tall)], wood, 18), m))
        pad = pads[n % len(pads)]
        soft.setdefault(pad, []).append(placed(fuse("pad", [ball((0, tall + 0.026, 0), (0.172, 0.030, 0.158))], 0.013, pad, (0.004, 9), 3, 520), m))
        mark(f"{isle.name}_seat_{n:02}", (foot[0], foot[1] + tall + 0.046, foot[2]))
        taken.append((sx, sz, 0.23))
    join(f"{isle.name}_path", stones)
    join(f"{isle.name}_seats_wood", stumps)
    for k, (_, parts) in enumerate(soft.items()):
        join(f"{isle.name}_seats_pad{k}", parts)
    return taken


# ---------------------------------------------------------------- the first island: the cosy home
home = Island("home", (0.0, 0.0, 0.0), 2.36, 2.25, 2, ("rock", "moss"), 17000, [(-0.66, -1.30, 0.92, 0.10)], 0.055)
house(home, -0.66, -1.30, 0.20)
blossom_tree(home, 1.36, -1.02, 1.06, 0.60, ("bloom", "petal_a", "petal_b", "petal_c"), 2600)
free = way(home, [(-1.02, 1.72), (0.0, 1.62), (1.02, 1.62), (1.72, 1.00), (0.95, 0.72), (0.0, 0.80), (-1.0, 0.76), (-1.76, 0.48), (-1.32, 0.05), (-0.50, -0.14)], 12, "stone", "wood", ("pad_a", "pad_b", "pad_c"), {11: (0.46, -0.08)})
lantern(home, 0, -0.02, 1.20)
lantern(home, 1, 1.42, 0.44)
lantern(home, 2, -1.62, -0.22)
fence(home, "a", 156, 214, 0.89, "wood")
fence(home, "b", 14, -62, 0.89, "wood")
bush(home, 0, 0.52, -0.62, 0.24, "bush", ears=True)
bush(home, 1, 1.86, -0.30, 0.17, "bush")
bush(home, 2, 0.52, -1.72, 0.20, "bush")
bush(home, 3, -1.62, -0.66, 0.15, "bush")
bush(home, 4, -1.62, 1.18, 0.14, "bush")
flowers(home, 110, ("bud_a", "bud_b", "bud_c"), [*free, (-0.66, -1.30, 0.90), (1.36, -1.02, 0.18), (-0.02, 1.20, 0.09), (1.42, 0.44, 0.09), (-1.62, -0.22, 0.09), (0.52, -0.62, 0.30), (1.86, -0.30, 0.28), (0.52, -1.72, 0.32), (-1.62, -0.66, 0.25), (-1.62, 1.18, 0.24)])
smoke = home.on(-0.66, -1.30)
mark("home_smoke", (-0.66 - 0.30 * math.cos(0.20) - 0.17 * math.sin(0.20), smoke[1] + 1.52, -1.30 + 0.30 * math.sin(0.20) - 0.17 * math.cos(0.20)))

# ---------------------------------------------------------------- islands that still sleep: whole places, only their colours are of mist
def spotted(isle, i, x, z, tall, foot, cap, dots):
    """A big mushroom with pale spots."""
    mushroom(isle, i, x, z, tall, foot, cap)
    m = Matrix.Translation(g(*isle.on(x, z, -0.02)))
    parts = []
    for k in range(7):
        a, up = k * 2.4 + i, 0.30 + 0.60 * ((k * 0.37) % 1)
        r, h = 0.45 * math.cos(up) * tall, (0.66 + 0.40 * math.sin(up)) * tall
        parts.append(ball((r * math.cos(a), h, r * math.sin(a)), (0.055 * tall, 0.030 * tall, 0.055 * tall)))
    placed(fuse(f"{isle.name}_mush{i}_spots", parts, 0.012 * tall, dots, (0, 1), 1, 500), m)


def rock(isle, i, x, z, size, mat):
    at = isle.on(x, z)
    balls = [ball((at[0] + dx * size, at[1] + 0.25 * size, at[2] + dz * size), (r * size, r * 0.8 * size, r * 0.9 * size)) for dx, dz, r in ((0, 0, 0.62), (0.45, 0.12, 0.42), (-0.32, 0.22, 0.36))]
    fuse(f"{isle.name}_rock{i}", balls, 0.07 * size, mat, (0.12 * size, 3 / size), 2, 700)


forest = Island("forest", (6.5, -0.25, -3.5), 1.62, 1.55, 5, ("forest_rock", "forest_moss"), 6400)
for i, (x, z, tall) in enumerate([(-1.14, -0.22, 1.10), (-0.70, -0.86, 1.50), (0.15, -1.00, 1.90), (0.96, -0.70, 1.40), (1.24, 0.02, 0.95), (-1.26, 0.28, 0.72), (0.55, -0.30, 1.05), (-0.30, -0.28, 0.85), (0.98, 0.56, 0.62)]):
    pine(forest, i, x, z, tall, "forest_tree" if i % 2 else "forest_tree_b", "forest_wood")
spotted(forest, 0, -0.62, 0.52, 0.52, "forest_pale", "forest_warm", "forest_pale")
spotted(forest, 1, -0.16, 0.86, 0.34, "forest_pale", "forest_warm", "forest_pale")
spotted(forest, 2, 0.42, 0.62, 0.42, "forest_pale", "forest_warm", "forest_pale")
rock(forest, 0, 0.16, 1.16, 0.20, "forest_rock")
rock(forest, 1, -1.08, 0.72, 0.24, "forest_rock")
flowers(forest, 30, ("forest_pale", "forest_warm"), [(-0.62, 0.52, 0.26), (-0.16, 0.86, 0.20), (0.42, 0.62, 0.24), (0.16, 1.16, 0.24), (-1.08, 0.72, 0.30), (0.98, 0.56, 0.24), (-1.26, 0.28, 0.2), (-1.14, -0.22, 0.28), (-0.70, -0.86, 0.36), (0.15, -1.00, 0.45), (0.96, -0.70, 0.34), (1.24, 0.02, 0.24), (0.55, -0.30, 0.26), (-0.30, -0.28, 0.22)])

beacon = Island("beacon", (1.9, -0.55, -9.6), 1.55, 1.60, 8, ("beacon_rock", "beacon_moss"), 6000)
at = (0.10, -0.28)
m = Matrix.Translation(g(*beacon.on(*at, -0.03)))
line = [(0.44, 0.0), (0.42, 0.10), (0.36, 0.55), (0.315, 1.05), (0.28, 1.55), (0.27, 1.72)]


def tower_part(name, low, high, mat):
    """A ring of the tower between two heights."""
    def r(h):
        for (r0, h0), (r1, h1) in zip(line, line[1:]):
            if h <= h1:
                return r0 + (r1 - r0) * (h - h0) / (h1 - h0)
        return line[-1][0]
    placed(lathe(name, [(r(low + (high - low) * k / 4), low + (high - low) * k / 4) for k in range(5)], mat, 30), m)


for k in range(5):
    tower_part(f"beacon_tower_ring{k}", 1.72 * k / 5, 1.72 * (k + 1) / 5, "beacon_warm" if k % 2 else "beacon_pale")
placed(lathe("beacon_tower_top", [(0.0, 1.721), (0.36, 1.725), (0.385, 1.76), (0.36, 1.80), (0.0, 1.80)], "beacon_wood", 30), m)
placed(lathe("beacon_tower_lamp", [(0.0, 1.801), (0.17, 1.81), (0.20, 1.94), (0.17, 2.08), (0.0, 2.09)], "beacon_light", 20), m)
placed(lathe("beacon_tower_hat", [(0.0, 2.095), (0.30, 2.10), (0.31, 2.13), (0.20, 2.27), (0.07, 2.42), (0.0, 2.48)], "beacon_warm", 26), m)
rails = []
for k in range(12):
    a = 2 * math.pi * k / 12
    rails.append(placed(slab("rail", (0.018, 0.13, 0.018), (0, 0, 0), "beacon_wood", 0.006), m @ Matrix.Translation(g(0.345 * math.cos(a), 1.865, 0.345 * math.sin(a)))))
v, uv, f = tube([g(0.345 * math.cos(2 * math.pi * k / 36), 1.935, 0.345 * math.sin(2 * math.pi * k / 36)) for k in range(37)], lambda u: 0.013, 6)
o = add("rail", v, f, "beacon_wood", uv, True)
rails.append(placed(o, m))
join("beacon_tower_rails", rails)
n = 10
arch = [(-0.10, 0.03), (0.10, 0.03)] + [(0.10 * math.cos(math.pi * k / n), 0.27 + 0.10 * math.sin(math.pi * k / n)) for k in range(n + 1)]
q = len(arch)
faces = [tuple(range(q)), tuple(reversed(range(q, 2 * q)))] + [(i, i + q, (i + 1) % q + q, (i + 1) % q) for i in range(q)]
placed(add("beacon_tower_door", [g(a, b, 0.455) for a, b in arch] + [g(a, b, 0.30) for a, b in arch], faces, "beacon_wood", smooth=False), m)
for k, (up, out) in enumerate([(0.78, 0.352), (1.26, 0.312)]):
    placed(fuse(f"beacon_tower_window{k}", [ball((0, up, out), (0.055, 0.075, 0.022), 0)], 0.010, "beacon_light", (0, 1), 1, 260), m)
bush(beacon, 0, -0.92, 0.10, 0.26, "beacon_tree")
bush(beacon, 1, 0.98, 0.18, 0.22, "beacon_tree")
bush(beacon, 2, -0.72, -0.82, 0.24, "beacon_tree")
rock(beacon, 0, 0.72, 0.80, 0.26, "beacon_rock")
rock(beacon, 1, -0.62, 0.88, 0.20, "beacon_rock")
fence(beacon, "a", 128, 200, 0.88, "beacon_wood")
fence(beacon, "b", 40, -30, 0.88, "beacon_wood")
flowers(beacon, 26, ("beacon_pale", "beacon_warm"), [(0.10, -0.28, 0.56), (-0.92, 0.10, 0.36), (0.98, 0.18, 0.32), (0.72, 0.80, 0.30), (-0.62, 0.88, 0.26), (-0.72, -0.82, 0.34)])

garden = Island("garden", (-6.3, 0.05, -5.0), 1.62, 1.55, 16, ("garden_rock", "garden_moss"), 6400)
# a round moon gate with a stone path through it
gate = (0.05, -0.30)
foot = garden.on(*gate)
ring = [g(foot[0] + 0.66 * math.sin(a), foot[1] + 0.60 - 0.66 * math.cos(a), foot[2]) for a in (math.radians(32) + (2 * math.pi - math.radians(64)) * k / 40 for k in range(41))]
v, uv, f = tube(ring, lambda u: 0.085, 12)
add("garden_gate", v, f, "garden_pale", uv, True)
for i, (x, z, size, ears, mat) in enumerate([(-1.06, -0.62, 0.32, False, "garden_bloom"), (0.98, -0.68, 0.32, False, "garden_bloom_b"), (0.10, -1.12, 0.38, False, "garden_tree"), (-1.02, 0.22, 0.24, True, "garden_tree"), (1.08, 0.12, 0.24, True, "garden_tree"), (-0.62, 0.86, 0.19, False, "garden_bloom_b"), (0.72, 0.82, 0.19, False, "garden_bloom")]):
    bush(garden, i, x, z, size, mat, ears)
path(garden, [(0.08, 1.35), (-0.06, 0.70), (0.10, 0.20), (0.05, -0.25)], 0.26, "garden_rock")
flowers(garden, 60, ("garden_pale", "garden_warm", "garden_bloom"), [(0.0, 1.2, 0.26), (-0.02, 0.8, 0.26), (0.06, 0.4, 0.26), (0.05, 0.0, 0.26), (0.05, -0.30, 0.34), (-0.6, -0.30, 0.16), (0.7, -0.30, 0.16), (-0.92, -0.62, 0.46), (0.98, -0.68, 0.42), (0.10, -1.12, 0.48), (-1.02, 0.22, 0.32), (1.08, 0.12, 0.32), (-0.62, 0.86, 0.27), (0.72, 0.82, 0.27)])

# ---------------------------------------------------------------- a way of lights from island to island
def trail(name, a, b, high, count, mat):
    line = bezier([g(*a), g(*a).lerp(g(*b), 0.35) + g(0, high, 0.6), g(*a).lerp(g(*b), 0.75) + g(0, high, 0.3), g(*b)], count)
    parts = [fuse("dot", [ball((p.x, p.z, -p.y), (0.060, 0.026, 0.060))], 0.013, mat, (0, 1), 1, 120) for p in line]
    join(name, parts)


trail("trail_a", (2.72, 0.02, -0.45), (4.75, -0.20, -2.65), 0.25, 9, "dots")
trail("trail_b", (5.75, -0.20, -5.35), (3.55, -0.45, -8.55), 0.35, 11, "dots_far")
trail("trail_c", (0.10, -0.45, -9.35), (-4.55, -0.05, -5.85), 0.45, 14, "dots_far")

# ---------------------------------------------------------------- clouds
def cloud(name, at, wide, tall, seed, mat, faces=2600, deep=0.6):
    rng = random.Random(seed)
    balls = []
    n = 13
    for i in range(n):
        u = (i + rng.uniform(0.2, 0.8)) / n * 2 - 1
        high = tall * (1 - abs(u) ** 1.8) * rng.uniform(0.55, 1.0) + tall * 0.22
        balls.append(ball((at[0] + u * wide, at[1] + high * 0.42, at[2] + rng.uniform(-1, 1) * wide * deep * 0.4), (high * rng.uniform(0.85, 1.15), high * rng.uniform(0.75, 0.95), high)))
    return fuse(name, balls, max(wide, 1) * 0.045, mat, (tall * 0.16, 1.9 / tall), 5, faces)


for i, (x, y, z, wide, tall, mat) in enumerate(
    [
        # around the home
        (-4.0, -2.55, 1.2, 2.2, 0.90, "cloud"),
        (-0.4, -3.25, 1.7, 2.2, 0.75, "cloud"),
        (3.7, -2.60, 1.5, 2.2, 0.95, "cloud"),
        (-2.6, -2.45, -2.6, 2.6, 1.05, "cloud"),
        (2.9, -2.55, -3.2, 2.6, 1.05, "cloud"),
        # under and between the others
        (7.6, -2.35, -2.2, 2.3, 1.00, "cloud"),
        (6.3, -2.60, -6.0, 2.6, 1.05, "cloud"),
        (9.9, -1.30, -5.2, 2.2, 1.10, "cloud"),
        (-7.7, -2.10, -3.2, 2.4, 1.05, "cloud"),
        (-5.2, -2.95, -7.4, 2.8, 1.05, "cloud"),
        (-10.2, -1.90, -6.6, 2.3, 1.10, "cloud"),
        (0.4, -2.75, -7.4, 2.8, 1.05, "cloud"),
        (3.9, -2.55, -10.6, 2.6, 1.00, "cloud"),
        (-1.4, -3.60, -11.6, 2.7, 1.00, "cloud"),
        # far away; the middle of the sky stays open: the moon and the sun go there
        (11.0, -2.30, -13.5, 3.2, 1.35, "cloud_far"),
        (-11.5, -3.10, -14.5, 3.3, 1.20, "cloud_far"),
        (5.4, -3.60, -17.0, 3.8, 1.20, "cloud_far"),
        (-3.6, -4.70, -17.5, 3.8, 1.15, "cloud_far"),
        (15.5, -1.40, -9.0, 3.2, 1.50, "cloud_far"),
        (-16.0, -2.20, -10.5, 3.4, 1.40, "cloud_far"),
        (13.0, -2.60, -1.5, 3.0, 1.30, "cloud_far"),
        (-12.8, -2.60, -1.0, 3.0, 1.30, "cloud_far"),
    ]
):
    cloud(f"cloud{i:02}_puff", (x, y, z), wide, tall, 40 + i, mat, 2600 if mat == "cloud" else 1500)

# ---------------------------------------------------------------- paper cranes; they are built around the middle of the world, the game lets them fly
def crane(i):
    def sheet(what, points, faces):
        add(f"crane{i}_{what}", [g(*(0.30 * c for c in p)) for p in points], faces, "paper", None, True, False)

    # the head looks along +x
    sheet("body", [(0.95, 0.42, 0), (0.70, 0.50, 0), (0.30, 0.02, 0.07), (0.30, 0.02, -0.07), (-0.10, -0.12, 0), (-0.35, 0.05, 0.05), (-0.35, 0.05, -0.05), (-1.00, 0.48, 0), (0.0, 0.20, 0)],
          [(1, 0, 2), (1, 3, 0), (0, 3, 2), (2, 3, 4), (4, 5, 2), (4, 3, 6), (5, 4, 6), (5, 6, 7), (2, 5, 8), (3, 8, 6), (5, 7, 8), (6, 8, 7), (1, 2, 8), (1, 8, 3)])
    for name, side in (("left", -1), ("right", 1)):
        sheet(name, [(0.30, 0.06, 0.04 * side), (-0.34, 0.06, 0.04 * side), (0.02, 0.10, 0.62 * side), (-0.20, 0.06, 1.18 * side), (0.12, 0.13, 0.36 * side)], [(0, 1, 4), (0, 4, 2), (1, 2, 4), (1, 3, 2)])


for i in range(3):
    crane(i)

# the game keeps this sheet behind everything, wherever the player looks
grid("sky", 1, 1, lambda u, v: g(u - 0.5, v - 0.5, 0), lambda u, v: (u, v), "sky")


# ---------------------------------------------------------------- soft shadows
def thing(name):
    """The ground carries everything and is not checked; clouds may melt together."""
    isle, _, what = name.split(".")[0].partition("_")
    if isle.startswith(("cloud", "sky", "trail", "crane")) or what in ("rock", "moss", "path", "flowers", "tree_petals"):
        return None
    return f"{isle}_{what.split('_')[0]}"


FINE = {"wall": 0.10, "stone": 0.10, "wood": 0.12, "door": 0.08}
meshes = [o for o in scene.objects if o.type == "MESH"]
for o in meshes:
    what = o.name.split("_")[-1] if "_house_" in o.name else ""
    prepare(o, FINE.get(what))
if problems := crossings(meshes, thing):
    print("\n".join(problems))
    raise SystemExit(1)
bake_shadows(meshes, 0.55)
for o in meshes:
    if o.name.startswith("cloud"):  # light wanders inside a cloud
        soften(o, lambda v: 0.45 + 0.55 * v)
    if "_roof" in o.name:
        soften(o, lambda v: 0.40 + 0.60 * v)
    if "petals" in o.name or "flowers" in o.name:
        soften(o, lambda v: 0.70 + 0.30 * v)
export(target, meshes, "ISLES")
if rest:
    colours = {"moss": "86B84E", "rock": "D2B48E", "cloud": "E8F0FF", "roof": "F0694F", "wood": "C08A5C", "stone": "D8C8AE", "pad_a": "F48FA6", "pad_b": "FFC63F", "pad_c": "3E9DB0", "bloom": "F59AB4", "petal": "FFC6DC", "bush": "6FAA4E", "forest_moss": "9FD6A8", "forest_tree": "6FBFA0", "forest_warm": "FFA08A", "beacon_warm": "FF9E88", "garden_moss": "B8DC9C", "garden_bloom": "F7A8C8", "garden_tree": "88C89A"}
    views = {"home": ((0, 0.2, 0.2), 24, 9.6), "top": ((0, 0, 0), 80, 10), "forest": ((6.5, 0.2, -3.5), 20, 7.5), "beacon": ((1.9, 0.4, -9.6), 16, 8), "garden": ((-6.3, 0.4, -5.0), 20, 7.5), "world": ((0, 0, -4), 26, 22)}
    bpy.data.objects["sky"].hide_render = True
    for name in rest[1:]:
        look, pitch, far = views[name]
        preview(f"{rest[0]}{name}.png", look, pitch, far, colours, (look[0] - 5, look[1] + 7, look[2] + 5), 900)
        for o in [o for o in scene.objects if o.type in ("LIGHT", "CAMERA")]:
            bpy.data.objects.remove(o)
