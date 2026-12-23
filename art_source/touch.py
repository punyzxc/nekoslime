"""Finds things that go through each other. Every place runs it before anything is baked, see `room/build_room.py`.

Alone:  blender --background --factory-startup --python touch.py -- <place.glb>
"""
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

DEEP = 0.004  # things may lie on each other, but not sink deeper than this
UP = Vector((0.0131, 0.0072, 1)).normalized()


def _inside(tree, p):
    hits, at = 0, p
    while hits < 64:
        q, _, _, _ = tree.ray_cast(at, UP)
        if q is None:
            break
        hits, at = hits + 1, q + UP * 1e-5
    return hits % 2 == 1


class _Thing:
    def __init__(self, name, objects):
        self.name, self.points, self.faces = name, [], []
        for o in objects:
            start = len(self.points)
            self.points += [o.matrix_world @ v.co for v in o.data.vertices]
            self.faces += [[start + i for i in p.vertices] for p in o.data.polygons]
        self.tree = BVHTree.FromPolygons(self.points, self.faces)
        self.low = Vector([min(p[k] for p in self.points) for k in range(3)])
        self.high = Vector([max(p[k] for p in self.points) for k in range(3)])

    def near(self, p, gap=0.0):
        return all(self.low[k] - gap <= p[k] <= self.high[k] + gap for k in range(3))


def crossings(objects, thing_of, open_things=(), floor=None):
    """`thing_of(name)`: which thing a part belongs to, None = do not look at it. `open_things` are sheets without an inside.
    `floor`: a flat thing and its height; nothing over or under it may go through. Returns lines of text, the worst first."""
    groups = {}
    for o in objects:
        if key := thing_of(o.name):
            groups.setdefault(key, []).append(o)
    things = [_Thing(k, v) for k, v in groups.items()]
    found = []
    if floor:
        flat = next(t for t in things if t.name == floor[0])
        things.remove(flat)
        for t in things:
            p = min((p for p in t.points if all(flat.low[k] < p[k] < flat.high[k] for k in (0, 1))), key=lambda p: p.z, default=None)
            if p and p.z < floor[1] - DEEP:
                found.append((floor[1] - p.z, t.name, floor[0], p))
    for i, a in enumerate(things):
        for b in things[i + 1 :]:
            if any(a.low[k] > b.high[k] or b.low[k] > a.high[k] for k in range(3)):
                continue
            worst = (0.0, None)
            for one, other in ((a, b), (b, a)):
                if other.name.startswith(tuple(open_things)):
                    continue
                for p in one.points:
                    if other.near(p) and _inside(other.tree, p):
                        worst = max(worst, (other.tree.find_nearest(p)[3], p), key=lambda w: w[0])
            if worst[1] is None and (cross := a.tree.overlap(b.tree)):
                # no corner is inside, but the surfaces cut each other: long edges, sheets
                if len(cross) > 8:
                    worst = (0.001 * len(cross), a.points[a.faces[cross[0][0]][0]])
            if worst[0] > DEEP:
                found.append((worst[0], a.name, b.name, worst[1]))
    return [f"TOUCH {a} goes through {b} by {d:.3f} at x {p.x:.2f} y {p.z:.2f} z {-p.y:.2f}" for d, a, b, p in sorted(found, key=lambda f: -f[0])]


if __name__ == "__main__":
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=sys.argv[sys.argv.index("--") + 1])
    lines = crossings([o for o in bpy.context.scene.objects if o.type == "MESH"], lambda n: n.split(".")[0].split("_")[0])
    print("\n".join(lines) or "TOUCH nothing")
    raise SystemExit(bool(lines))
