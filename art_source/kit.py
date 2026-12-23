"""Tools for building places: every place script imports them, see `room/build_room.py` and `isles/build_isles.py`.

Numbers are written the way the game sees them: x right, y up, z towards the player, 1 = width of a cat.
The game looks things up by the names of materials; soft shadows are baked into the colour of vertices.
"""
import math
import random

import bmesh
import bpy
from mathutils import Matrix, Vector, noise


def empty_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    return bpy.context.scene


def g(x, y, z):
    return Vector((x, -z, y))


def material(name, double=False):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_backface_culling = not double
    return m


def add(name, verts, faces, mat, uvs=None, double=False, smooth=True):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    if uvs:
        layer = me.uv_layers.new(name="UVMap")
        for loop in me.loops:
            layer.data[loop.index].uv = uvs[loop.vertex_index]
    me.materials.append(material(mat, double))
    me.shade_smooth() if smooth else None
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def use(o):
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o
    return o


def modify(o, kind, **settings):
    m = o.modifiers.new(kind, kind)
    for k, v in settings.items():
        setattr(m, k, v)
    return m


def apply_all(o):
    use(o)
    bpy.ops.object.convert(target="MESH")
    return o


def grid(name, nu, nv, at, uv, mat, double=False):
    verts = [at(i / nu, j / nv) for j in range(nv + 1) for i in range(nu + 1)]
    uvs = [uv(i / nu, j / nv) for j in range(nv + 1) for i in range(nu + 1)]
    faces = [(a, a + 1, a + nu + 2, a + nu + 1) for j in range(nv) for a in range(j * (nu + 1), j * (nu + 1) + nu)]
    return add(name, verts, faces, mat, uvs, double)


def slab(name, size, at, mat, soft=0.02, turn=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1)
    o = bpy.context.object
    o.name = name
    o.data.transform(Matrix.Diagonal((size[0], size[2], size[1], 1)))
    o.data.materials.append(material(mat))
    modify(o, "BEVEL", width=min(soft, min(size) * 0.45), segments=4)
    apply_all(o)
    o.data.shade_smooth()
    o.matrix_world = Matrix.Translation(g(*at)) @ Matrix.Rotation(turn, 4, "Z")
    return o


def smooth(a, b, x):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def follow(points, count):
    """Even steps along a soft curve through `points` of (radius, height)."""
    fine = []
    for i in range(len(points) - 1):
        p = [Vector(points[min(max(i + k, 0), len(points) - 1)]) for k in (-1, 0, 1, 2)]
        for k in range(40):
            t = k / 40
            fine.append(0.5 * (2 * p[1] + (p[2] - p[0]) * t + (2 * p[0] - 5 * p[1] + 4 * p[2] - p[3]) * t * t + (3 * p[1] - p[0] - 3 * p[2] + p[3]) * t**3))
    fine.append(Vector(points[-1]))
    way = [0.0]
    for a, b in zip(fine, fine[1:]):
        way.append(way[-1] + (b - a).length)

    def at(d):
        d = min(max(d, 0.0), way[-1])
        k = next((k for k in range(1, len(way)) if way[k] >= d), len(way) - 1)
        return fine[k - 1].lerp(fine[k], (d - way[k - 1]) / max(way[k] - way[k - 1], 1e-9))

    return at, way[-1]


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


# ---------------------------------------------------------------- soft heaps: rocks, clouds, bushes, crowns
def ball(at, size, turn=0.0, taper=0.0):
    """An egg for `fuse`. `taper` > 0 makes it a drop that hangs down."""
    return at, size if isinstance(size, tuple) else (size,) * 3, turn, taper


def keep_biggest(o):
    """The tips of thin drops may come off as crumbs; they go away."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    left, bodies = set(bm.verts), []
    while left:
        body, front = set(), [left.pop()]
        while front:
            v = front.pop()
            body.add(v)
            for e in v.link_edges:
                other = e.other_vert(v)
                if other in left:
                    left.discard(other)
                    front.append(other)
        bodies.append(body)
    big = max(map(len, bodies))
    bmesh.ops.delete(bm, geom=[v for b in bodies if len(b) < big * 0.05 for v in b], context="VERTS")
    bm.to_mesh(o.data)
    bm.free()


def fuse(name, balls, voxel, mat, bumps=(0.0, 1.0), soft=4, faces=4000, smooth=True):
    """Melts eggs into one soft body. `bumps`: how high and how often it is lumpy."""
    bm = bmesh.new()
    for at, size, turn, taper in balls:
        made = bmesh.ops.create_icosphere(bm, subdivisions=3, radius=1)["verts"]
        for v in made:
            thin = 1 - taper * max(-v.co.z, 0) ** 1.2
            high = size[0] * 0.3 if taper and v.co.z > 0 else size[1]  # a hanging drop is flat on top
            v.co = Vector((v.co.x * thin * size[0], v.co.y * thin * size[2], v.co.z * high))
        bmesh.ops.transform(bm, matrix=Matrix.Translation(g(*at)) @ Matrix.Rotation(turn, 4, "Z"), verts=made)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    modify(o, "REMESH", mode="VOXEL", voxel_size=voxel)
    apply_all(o)
    keep_biggest(o)
    if bumps[0]:
        normals = [v.normal.copy() for v in o.data.vertices]
        for v, n in zip(o.data.vertices, normals):
            v.co += n * bumps[0] * (0.45 - min(noise.voronoi(v.co * bumps[1])[0][0], 0.9))
    modify(o, "SMOOTH", factor=0.5, iterations=soft)
    have = sum(len(p.vertices) - 2 for p in o.data.polygons)
    if have > faces:
        modify(o, "DECIMATE", ratio=faces / have)
    apply_all(o)
    o.data.materials.append(material(mat))
    if smooth:
        o.data.shade_smooth()
    return o


# ---------------------------------------------------------------- leaves
def leaf(length, width, droop, fold=0.26, seed=0.0):
    """Points of one leaf along +Z of the game, its face up; uv: across -1..1, along 0..1."""
    nu, nv = 8, 16
    verts, uvs, faces = [], [], []
    for j in range(nv + 1):
        v = j / nv
        half = width * 0.5 * max(math.sin(math.pi * min(v, 0.999) ** 0.74), 0.035) ** 0.80 * (1 - 0.35 * v**6)
        for i in range(nu + 1):
            u = i / nu * 2 - 1
            x = u * half
            wave = 0.035 * length * math.sin(v * 7 + seed + u) * u * u
            verts.append(g(x, abs(x) * fold - droop * v * v + wave + 0.04 * length * math.sin(v * math.pi), v * length))
            uvs.append((u, v))
    for j in range(nv):
        for a in range(j * (nu + 1), j * (nu + 1) + nu):
            faces.append((a, a + 1, a + nu + 2, a + nu + 1))
    return verts, uvs, faces


def pose(at, along, face):
    """Puts a leaf at `at`: it grows `along` and shows its upper side to `face` (both as the game sees them)."""
    y = -g(*along).normalized()
    face = g(*face)
    up = (face - y * face.dot(y)).normalized()
    return Matrix.Translation(at) @ Matrix((y.cross(up), y, up)).transposed().to_4x4()


def tube(points, radius, sides=8):
    verts, uvs, faces = [], [], []
    a = Vector((1, 0.3, 0.1))
    for k, p in enumerate(points):
        d = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
        a = (a - d * a.dot(d)).normalized()  # carried along, so the tube is never twisted
        b = d.cross(a)
        for i in range(sides):
            t = 2 * math.pi * i / sides
            verts.append(p + (a * math.cos(t) + b * math.sin(t)) * radius(k / (len(points) - 1)))
            uvs.append((0.5, k / len(points)))
    for k in range(len(points) - 1):
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((k * sides + i, k * sides + j, (k + 1) * sides + j, (k + 1) * sides + i))
    return verts, uvs, faces


def bunch(name, origin, parts, double=True):
    """Joins (points, uvs, faces, matrix, material) into one object that turns round `origin`."""
    verts, uvs, faces, mats, names = [], [], [], [], []
    for v, uv, f, m, mat in parts:
        start = len(verts)
        verts += [m @ p - origin for p in v]
        uvs += uv
        faces += [tuple(i + start for i in q) for q in f]
        if mat not in names:
            names.append(mat)
        mats += [names.index(mat)] * len(f)
    o = add(name, verts, faces, names[0], uvs, double)
    for n in names[1:]:
        o.data.materials.append(material(n, double))
    o.data.polygons.foreach_set("material_index", mats)
    o.location = origin
    return o


def bezier(points, count):
    out = []
    for k in range(count):
        q, t = [Vector(p) for p in points], k / (count - 1)
        while len(q) > 1:
            q = [a.lerp(b, t) for a, b in zip(q, q[1:])]
        out.append(q[0])
    return out


# ---------------------------------------------------------------- soft shadows, kept in the vertices
def slice_evenly(o, step):
    """Flat sides get points inside, so that soft shadows have where to live."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    low = [min(v.co[k] for v in bm.verts) for k in range(3)]
    high = [max(v.co[k] for v in bm.verts) for k in range(3)]
    for k in range(3):
        parts = int((high[k] - low[k]) / step)
        for i in range(1, parts):
            normal = Vector([k == j for j in range(3)])
            at = normal * (low[k] + (high[k] - low[k]) * i / parts)
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=at, plane_no=normal, dist=1e-4)
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=3e-4)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges[:], dist=3e-4)
    bm.to_mesh(o.data)
    bm.free()


def prepare(o, step=None):
    """Makes a mesh ready for baking. `step`: cut flat sides into pieces of this size."""
    if step:
        slice_evenly(o, step)
        # a big flat side must stay flat: its rounded edges may not bend the light on it
        o.data.shade_smooth()
        modify(o, "WEIGHTED_NORMAL", weight=100, keep_sharp=False)
        apply_all(o)
    if not o.data.uv_layers:
        o.data.uv_layers.new(name="UVMap")
    for c in list(o.data.color_attributes):
        o.data.color_attributes.remove(c)
    o.data.color_attributes.new("shade", "FLOAT_COLOR", "POINT")
    o.data.color_attributes.active_color_index = 0
    o.data.color_attributes.render_color_index = 0


def bake_shadows(meshes, distance, samples=48):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    for d in prefs.devices:
        d.use = d.type == "OPTIX"
    scene.cycles.device = "GPU"
    scene.cycles.samples = samples
    scene.world = bpy.data.worlds.new("w")
    scene.world.light_settings.distance = distance
    for o in meshes:
        use(o)
        bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")


def soften(o, change):
    """Rewrites the baked shadow of one thing."""
    for c in o.data.color_attributes["shade"].data:
        c.color = [change(v) for v in c.color[:3]] + [1]


def export(target, meshes, title):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(
        filepath=target,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_animations=False,
        export_vertex_color="ACTIVE",
        export_active_vertex_color_when_no_material=True,
        export_materials="EXPORT",
        export_tangents=False,
    )
    count = lambda o: sum(len(p.vertices) - 2 for p in o.data.polygons)  # noqa: E731
    print(f"{title} {len(meshes)} things, {sum(map(count, meshes))} triangles")
    for o in sorted(meshes, key=lambda o: -count(o))[:12]:
        print("  ", o.name, count(o))


def preview(path, look, pitch, distance, colours=None, lamp=(-3, 4, 3.5), power=180):
    """What the shapes look like, without the materials of the game. `colours`: by the start of a material's name."""
    scene = bpy.context.scene
    for m in bpy.data.materials:
        m.use_nodes = True
        t = m.node_tree
        b = t.nodes.get("Principled BSDF")
        c = t.nodes.new("ShaderNodeVertexColor")
        tint = next((v for k, v in (colours or {}).items() if m.name.startswith(k)), None)
        if tint:
            mix = t.nodes.new("ShaderNodeMix")
            mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
            mix.inputs[0].default_value = 1
            mix.inputs[7].default_value = (*(((int(tint[i : i + 2], 16) / 255) ** 2.2) for i in (0, 2, 4)), 1)
            t.links.new(c.outputs[0], mix.inputs[6])
            t.links.new(mix.outputs[2], b.inputs["Base Color"])
        else:
            t.links.new(c.outputs[0], b.inputs["Base Color"])
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.48, 0.6, 1)
    light = bpy.data.objects.new("l", bpy.data.lights.new("l", "AREA"))
    light.data.energy, light.data.size = power, 3
    light.location = g(*lamp)
    light.rotation_euler = (g(0, 0.4, 0) - light.location).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(light)
    cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", math.radians(30)
    at, tilt = g(*look), math.radians(pitch)
    cam.location = at + g(0, math.sin(tilt), math.cos(tilt)) * distance
    cam.rotation_euler = (at - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.cycles.samples, scene.cycles.use_denoising = 32, True
    scene.render.resolution_x, scene.render.resolution_y = 1280, 720
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
