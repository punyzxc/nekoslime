"""The room of the first screen: soft things are simulated here, hard ones come from props.sculta.

blender --background --factory-startup --python build_room.py -- <props.glb> <room.glb> [preview.png]

Numbers are written the way the game sees them: x right, y up, z towards the player, 1 = width of a cat.
The game looks things up by the names of materials; soft shadows are baked into the colour of vertices.
"""
import math
import random
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

sys.path.append(str(Path(__file__).resolve().parents[1]))
from kit import *  # noqa: E402, F403
from touch import crossings  # noqa: E402

props, target, *rest = sys.argv[sys.argv.index("--") + 1 :]
scene = empty_scene()
random.seed(7)


# ---------------------------------------------------------------- the cushion: round, full, gathered at the seam
SIDE = [(0.0, 0.372), (0.45, 0.374), (0.78, 0.402), (1.00, 0.446), (1.17, 0.418), (1.275, 0.318), (1.318, 0.200), (1.292, 0.090), (1.200, 0.016), (1.0, 0.004)]
profile, whole = follow(SIDE, 0)
SEAM = next(d / 1000 for d in range(int(whole * 1000)) if profile(d / 1000).x > 1.262)
gathers = []
turn = 0.0
while turn < 2 * math.pi - 0.07:
    gathers.append((turn, random.uniform(0.35, 1.0), random.uniform(0.022, 0.040), random.uniform(0.13, 0.40), random.uniform(0.05, 0.16)))
    turn += random.uniform(0.085, 0.19)


def puff(angle, d):
    """How far the cloth stands out here: deep soft folds that run out of the seam."""
    out = 0.012 * noise.noise(Vector((math.sin(angle) * 2.2, math.cos(angle) * 2.2, d * 1.5)))
    out += 0.016 * math.exp(-(((d - SEAM + 0.17) / 0.13) ** 2)) + 0.010 * math.exp(-(((d - SEAM - 0.13) / 0.10) ** 2))
    for at, deep, wide, up, down in gathers:
        delta = (angle - at + math.pi) % (2 * math.pi) - math.pi
        if abs(delta) < 0.2:
            far = (SEAM - d) / up if d < SEAM else (d - SEAM) / down
            spread = wide * (1 + 0.8 * min(far, 2))
            out -= 0.034 * deep * math.exp(-far * far * 1.6) * math.exp(-((delta / spread) ** 2))
    return out - 0.022 * math.exp(-(((d - SEAM) / 0.022) ** 2))


def bed_point(u, v):
    angle, d = 2 * math.pi * u, whole * v
    p, q = profile(d), profile(d + 0.004) - profile(d - 0.004)
    out = Vector((-q.y, q.x)).normalized() * puff(angle, d) * smooth(0.25, 0.6, p.x)
    r, h = p.x + out.x, p.y + out.y
    return g(-r * math.sin(angle), max(h, 0.002), -r * math.cos(angle))


grid("cushion", 300, 52, bed_point, lambda u, v: (u, v * whole), "wool").data.flip_normals()
line = profile(SEAM)
piping = [(line.x + 0.004 + 0.016 * math.cos(t), line.y + 0.016 * math.sin(t)) for t in (2 * math.pi * k / 8 for k in range(9))]
grid("piping", 200, 8, lambda u, v: g(-piping[round(v * 8)][0] * math.sin(2 * math.pi * u), piping[round(v * 8)][1] + 0.003 * math.sin(u * 190), -piping[round(v * 8)][0] * math.cos(2 * math.pi * u)), lambda u, v: (u, SEAM + 0.05 * v), "wool")


# ---------------------------------------------------------------- the plaid: a corner of it hangs over the edge
HANG = [p for p in SIDE if p[0] <= 1.28] + [(1.330, 0.200), (1.340, 0.100), (1.375, 0.030), (1.470, 0.016), (1.700, 0.016)]
fall, _ = follow([(r, h) for r, h in HANG], 0)
SIZE, TIP, NARROW = 1.70, 1.62, 0.62


def plaid_point(a, b):
    across, along = (a - b) * SIZE * 0.7071 * NARROW, TIP - (a + b) * SIZE * 0.7071
    c, s = math.cos(0.10), math.sin(0.10)
    x, z = across * c + along * s - 0.02, along * c - across * s
    angle, d = math.atan2(x, z), math.hypot(x, z)
    p = fall(d)
    loose = smooth(0.98, 1.50, d)
    wave = 0.5 + 0.5 * math.sin(angle * 19 + 0.6 + 0.9 * math.sin(d * 3)) * (0.75 + 0.25 * math.sin(angle * 5))
    border = smooth(0.0, 0.12, min(a, b, 1 - a, 1 - b))
    lift = 0.012 + border * (0.010 + 0.008 * noise.noise(Vector((x * 3, z * 3, 4))) + 0.020 * wave * smooth(0.8, 1.1, d) * (1 - loose))
    r = p.x + 0.016 * smooth(1.0, 1.2, d) + 0.095 * loose * wave
    return g(r * math.sin(angle), p.y + lift * (1 - 0.6 * loose), r * math.cos(angle))


cloth = grid("throw", 64, 64, plaid_point, lambda u, v: (u * SIZE, v * SIZE), "plaid", True)
modify(cloth, "SOLIDIFY", thickness=0.012, offset=1)
apply_all(cloth)

# ---------------------------------------------------------------- hard little things
bpy.ops.import_scene.gltf(filepath=props)
R = Matrix.Rotation
places = {
    "pad": Matrix.Translation(g(-2.27, 0.212, 0.42)) @ R(0.20, 4, "Z") @ R(math.radians(57), 4, "X"),
    "book_a": Matrix.Translation(g(-1.50, 0.0630, 1.09)) @ R(-0.34, 4, "Z"),
    "book_b": Matrix.Translation(g(-1.53, 0.1760, 1.08)) @ R(-0.24, 4, "Z"),
    "mug": Matrix.Translation(g(-1.45, 0.2265, 1.09)) @ R(0.30, 4, "Z"),
    "lamp": Matrix.Translation(g(1.60, 0, -0.45)),
    "shelf": Matrix.Translation(g(1.46, 0, -1.25)),
}
for o in [o for o in scene.objects if o.type == "MESH" and o.name.split("_")[0] in ("pad", "book", "mug", "lamp", "shelf")]:
    key = "_".join(o.name.split("_")[:2]) if o.name.startswith("book") else o.name.split("_")[0]
    o.parent = None
    o.data = o.data.copy()
    use(o)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    o.matrix_world = places[key]
    bpy.ops.object.shade_auto_smooth(angle=math.radians(38))
    apply_all(o)
for o in [o for o in scene.objects if o.type == "EMPTY"]:
    bpy.data.objects.remove(o)

for i, (h, x) in enumerate([(0.44, 0.0), (0.50, 0.092), (0.40, 0.184)]):
    slab(f"tome_{i}", (0.080, h, 0.34), (2.12 + x, 1.378 + h / 2, -1.33), f"tome_{i}", 0.018)


# a cat made of china
def figurine():
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=40, v_segments=24, radius=1, matrix=Matrix.Translation((0, 0, 0.140)) @ Matrix.Diagonal((0.190, 0.165, 0.150, 1)))
    for s in (-1, 1):
        ear = Matrix.Translation((s * 0.112, 0, 0.262)) @ R(s * 0.32, 4, "Y") @ Matrix.Diagonal((0.060, 0.034, 0.078, 1))
        bmesh.ops.create_uvsphere(bm, u_segments=20, v_segments=14, radius=1, matrix=ear)
    me = bpy.data.meshes.new("figurine")
    bm.to_mesh(me)
    o = bpy.data.objects.new("figurine", me)
    scene.collection.objects.link(o)
    me.materials.append(material("figurine"))
    modify(o, "REMESH", mode="VOXEL", voxel_size=0.012)
    modify(o, "SMOOTH", factor=0.5, iterations=7)
    modify(o, "DECIMATE", ratio=0.35)
    apply_all(o)
    o.data.shade_smooth()
    o.matrix_world = Matrix.Translation(g(1.79, 1.386, -1.10)) @ R(0.18, 4, "Z")


figurine()


# ---------------------------------------------------------------- leaves
SHOOTS = [
    ((-0.62, 2.95, -0.75), (-0.40, 1.52, -0.70), 12),
    ((-0.86, 2.95, -0.95), (-0.82, 1.80, -0.95), 9),
    ((-0.34, 2.95, -0.60), (-0.20, 1.98, -0.55), 8),
    ((-0.08, 2.95, -0.70), (0.06, 2.20, -0.60), 6),
    ((0.28, 2.95, -0.70), (0.50, 2.26, -0.62), 6),
    ((-1.08, 2.95, -0.80), (-1.16, 2.10, -0.85), 6),
    ((0.66, 2.95, -0.80), (0.92, 2.40, -0.70), 5),
    ((-0.50, 2.95, -1.12), (-0.60, 1.66, -1.18), 8),
]
for s, (start, end, count) in enumerate(SHOOTS):
    a, b = g(*start), g(*end)
    bend = g(0.16 * math.sin(s * 2.1 + 0.5), 0, 0.10)
    line = bezier([a, a.lerp(b, 0.35) + bend, a.lerp(b, 0.72) - bend * 0.7, b], 28)
    parts = [(*tube(line, lambda u: 0.0095 * (1 - 0.6 * u), 6), Matrix(), "bark")]
    for k in range(count):
        u = (k + 0.6) / count
        at = line[int(u * 27)]
        side = 1 if k % 2 else -1
        last = k + 1 == count
        roll = 0.06 if last else side * random.uniform(0.45, 1.05)
        size = random.uniform(0.25, 0.36) * (0.86 if last else 1)
        along = (math.sin(roll), -math.cos(roll), random.uniform(-0.15, 0.55))
        face = (random.uniform(-0.5, 0.5), 0.55, 1.0)
        light = at.x > -0.45 and random.random() < 0.62
        mat = "leaf_sun" if light else random.choice(["leaf", "leaf", "leaf_dark"])
        parts.append((*leaf(size, size * random.uniform(0.54, 0.64), size * random.uniform(0.1, 0.34), seed=k * 1.7), pose(at, along, face), mat))
    bunch(f"vine_{s}", a, parts)

# leaves close to the lens: where they grow, then angle from the right against the clock, length, width
NEAR = {
    "near_left": ((-2.78, 0.66, 1.30), [(74, 0.50, 0.25), (40, 0.52, 0.28), (8, 0.50, 0.28), (-26, 0.42, 0.24)]),
    "near_right": ((0.96, 0.20, 2.10), [(152, 0.62, 0.33), (118, 0.54, 0.29), (178, 0.50, 0.27)]),
}
for name, (foot, leaves) in NEAR.items():
    foot = g(*foot)
    parts = []
    for i, (angle, length, width) in enumerate(leaves):
        a = math.radians(angle)
        along = (math.cos(a), math.sin(a), 0.25 * math.sin(i * 2.4))
        parts.append((*leaf(length, width, length * 0.24, seed=i * 2.3), pose(foot + g(0, 0, 0.03 * i), along, (0.25 * math.sin(i * 1.7), 0.7, 0.9)), "leaf_near"))
    bunch(name, foot, parts)

# ---------------------------------------------------------------- walls, window, curtain
grid("table", 96, 44, lambda u, v: g(-6 + 12 * u, 0, 4.0 - 5.1 * v), lambda u, v: (12 * u, 5.1 * v), "table")
slab("table_edge", (12, 0.12, 0.06), (0, -0.062, -1.10), "table", 0.02)
grid("wall", 40, 24, lambda u, v: g(-7 + 14 * u, -2 + 7 * v, -2.36), lambda u, v: (14 * u, 7 * v), "wall")
left, right, low, high = 0.42, 3.62, 0.62, 3.10
mid = ((left + right) / 2, (low + high) / 2)
grid("pane", 1, 1, lambda u, v: g(left + (right - left) * u, low + (high - low) * v, -2.30), lambda u, v: ((right - left) * u, (high - low) * v), "pane")
w, tall, z = 0.115, high - low, -2.24
for i, (size, at) in enumerate(
    [((w * 1.3, tall + 0.2, 0.15), (x, mid[1], z)) for x in (left, right)]
    + [((right - left + 0.2, w * 1.2, 0.15), (mid[0], y, z)) for y in (low, high)]
    + [((w * 0.55, tall, 0.10), (x, mid[1], z)) for x in (1.21, 2.86)]
    + [((w * 1.35, tall, 0.14), (2.03, mid[1], z)), ((right - left, w * 0.55, 0.10), (mid[0], 2.02, z))]
    + [((right - left + 0.45, 0.08, 0.36), (mid[0], low - 0.10, z + 0.10))]
):
    slab(f"frame_{i}", size, at, "frame", 0.022)


def folds(u, v):
    a = u * 6 * 2 * math.pi
    a += 0.7 * math.sin(a * 0.37 + 1) + 0.25 * math.sin(v * 5)
    return g(-4.75 + u * 1.75 + 0.02 * math.sin(a * 2), 3.5 - 4.4 * v, -1.95 + 0.085 * math.sin(a) * (0.7 + 0.5 * v))


grid("curtain", 150, 20, folds, lambda u, v: (1.75 * u, 4.4 * v), "curtain", True)


# ---------------------------------------------------------------- soft shadows
ROUND = ("pane", "lamp", "vine", "near", "curtain", "table", "wall", "throw", "cushion", "piping", "figurine", "mug", "pad_stick", "pad_warm", "pad_cool", "pad_cross")
FINE = {"pad": 0.05, "book": 0.09, "tome": 0.12, "frame": 0.14}
meshes = [o for o in scene.objects if o.type == "MESH"]
for o in meshes:
    prepare(o, None if o.name.startswith(ROUND) else FINE.get(o.name.split("_")[0], 0.11))


def thing(name):
    """Parts of one thing may live inside each other."""
    first = name.split(".")[0].split("_")[0]
    if first == "book":
        return "_".join(name.split("_")[:2])
    # shoots of one plant hang through each other, as they do on a shelf; the glass sits in its frame
    return {"piping": "cushion", "pane": None, "wall": None, "frame": "window", "vine": "vines"}.get(first, name if first == "tome" else first)


if problems := crossings(meshes, thing, ("table", "curtain", "vines", "near"), ("table", 0.0)):
    print("\n".join(problems))
    raise SystemExit(1)
bake_shadows(meshes, 0.75)
for o in meshes:
    if o.name == "curtain":  # deep folds, but not black ones
        soften(o, lambda v: 0.62 + 0.38 * v)
    if "pages" in o.name or "screen" in o.name:  # hidden points of pages would darken the rest, glass has no pores
        soften(o, lambda _: 0.9)
export(target, meshes, "ROOM")
if rest:
    preview(rest[0], (-0.68, 0.84, 0), 5, 5.2)
