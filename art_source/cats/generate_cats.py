"""Procedural slime cat generator.

Run: blender --background --factory-startup --python art_source/cats/generate_cats.py -- <out_dir>

The body is one implicit field (rounded path through the cells + soft ears), meshed with OpenVDB
quads, projected back onto the field and given exact normals, so no facets or seams are visible.
One mesh per orientation: the ears always point away from the player (-Z), whatever the rotation.
"""
import json
import os
import sys

import bpy
import numpy as np
import openvdb as vdb

HERE = os.path.dirname(os.path.abspath(__file__))
CFG = json.load(open(os.path.join(HERE, "shape.json"), encoding="utf-8"))
B, E, M = CFG["body"], CFG["ears"], CFG["mesh"]


def smin(a, b, k):
    if k <= 1e-4:
        return np.minimum(a, b)
    h = np.maximum(k - np.abs(a - b), 0.0) / k
    return np.minimum(a, b) - h * h * k * 0.25


def profile(d, y):
    v = y - B["center_y"]
    n = np.where(v > 0, B["top_exponent"], B["bottom_exponent"])
    b = np.where(v > 0, B["top_height"], B["bottom_height"])
    k = ((np.maximum(d, 0) / B["half_width"]) ** n + (np.abs(v) / b) ** n) ** (1 / n)
    return (k - 1) * 0.34


def round_cone(p, a, b, r1, r2):
    ba = b - a
    l2 = float(ba @ ba)
    rr = r1 - r2
    a2 = l2 - rr * rr
    il2 = 1 / l2
    pa = p - a
    y = pa @ ba
    z = y - l2
    x2 = ((pa * l2 - np.outer(y, ba)) ** 2).sum(1)
    y2, z2 = y * y * l2, z * z * l2
    k = np.sign(rr) * rr * rr * x2
    side = (np.sqrt(x2 * a2 * il2) + y * rr) * il2 - r1
    tip = np.sqrt(x2 + z2) * il2 - r2
    base = np.sqrt(x2 + y2) * il2 - r1
    return np.where(np.sign(z) * a2 * z2 > k, tip, np.where(np.sign(y) * a2 * y2 < k, base, side))


def join(f, arm, k, joint):
    """Two arms meet with a fillet on the inner side only, so the outer corner stays inside its cell."""
    if k <= 0:
        return np.minimum(f[0], arm[0]), np.where((arm[0] < f[0])[:, None], arm[1], f[1])
    away = np.minimum(np.linalg.norm(f[1] - joint, axis=1), np.linalg.norm(arm[1] - joint, axis=1))
    u = np.clip(away / 0.22, 0, 1)
    k = np.maximum(k * u * u * (3 - 2 * u), 1e-6)
    h = np.maximum(k - np.abs(f[0] - arm[0]), 0) / k
    return np.minimum(f[0], arm[0]) - h * h * k * 0.25, np.where((arm[0] < f[0])[:, None], arm[1], f[1])


def field(p, cells, links):
    xz, y = p[:, [0, 2]], p[:, 1]
    if not links:
        f = profile(np.linalg.norm(xz - cells[0], axis=1), y)
    else:
        far = (np.full(len(p), 1e5), np.zeros((len(p), 2)))
        body, arm, k, joint = far, far, 0.0, cells[0]
        for i, j, corner in links:
            if corner:
                body, arm, k, joint = join(body, arm, k, joint), far, B["corner_blend"] * corner, cells[i]
            a, ab = cells[i], cells[j] - cells[i]
            near = a + np.clip((xz - a) @ ab / (ab @ ab), 0, 1)[:, None] * ab
            d = np.linalg.norm(xz - near, axis=1)
            arm = np.minimum(arm[0], d), np.where((d < arm[0])[:, None], near, arm[1])
        f = profile(join(body, arm, k, joint)[0], y)
    head = np.array([cells[0][0], 0.0, cells[0][1]])
    for s in (-1, 1):
        flip = np.array([s, 1, 1])
        f = smin(f, round_cone(p - head, np.array(E["base"]) * flip, np.array(E["tip"]) * flip,
                               E["base_radius"], E["tip_radius"]), E["blend"])
    return f


def gradient(p, cells, links, e=0.004):
    g = np.empty_like(p)
    for i in range(3):
        o = np.zeros(3)
        o[i] = e
        g[:, i] = (field(p + o, cells, links) - field(p - o, cells, links)) / (2 * e)
    return g


def build(cells, links):
    h = M["voxel"]
    lo = np.array([cells[:, 0].min() - 0.62, -0.10, cells[:, 1].min() - 0.62])
    hi = np.array([cells[:, 0].max() + 0.62, 0.95, cells[:, 1].max() + 0.62])
    n = np.ceil((hi - lo) / h).astype(int) + 1
    g = np.stack(np.meshgrid(*[np.arange(k) for k in n], indexing="ij"), -1).reshape(-1, 3) * h + lo
    grid = vdb.FloatGrid(1.0)
    grid.copyFromArray(field(g, cells, links).reshape(n).astype(np.float32))
    pts, quads = grid.convertToQuads(0.0)
    p = pts.astype(np.float64) * h + lo
    for _ in range(M["projection_steps"]):
        gr = gradient(p, cells, links)
        p -= gr * (field(p, cells, links) / np.maximum((gr ** 2).sum(1), 1e-3))[:, None]
    nrm = gradient(p, cells, links)
    nrm /= np.linalg.norm(nrm, axis=1)[:, None]
    q = quads.astype(np.int64)
    face_n = np.cross(p[q[:, 1]] - p[q[:, 0]], p[q[:, 2]] - p[q[:, 0]])
    if (face_n * nrm[q[:, 0]]).sum(1).mean() < 0:
        q = q[:, ::-1]
    return p, nrm, q


def main():
    out = sys.argv[sys.argv.index("--") + 1]
    os.makedirs(out, exist_ok=True)
    manifest = {}
    for name, s in CFG["shapes"].items():
        base = np.array(s["cells"], float)
        for turn in range(1 if len(base) == 1 else 4):
            cells = base.copy()
            for _ in range(turn):
                cells = np.stack([-cells[:, 1], cells[:, 0]], 1)
            p, nrm, q = build(cells, s["links"])
            key = f"cat_{name}_r{turn}"
            bpy.ops.wm.read_factory_settings(use_empty=True)
            me = bpy.data.meshes.new(key)
            z_up = lambda v: np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)  # the exporter turns Z-up into Y-up
            me.from_pydata(z_up(p).tolist(), [], q.tolist())
            me.shade_smooth()
            me.normals_split_custom_set_from_vertices(z_up(nrm).tolist())
            uv = me.uv_layers.new(name="UVMap")
            loops = np.empty(len(me.loops), np.int64)
            me.loops.foreach_get("vertex_index", loops)
            uv.data.foreach_set("uv", (p[loops][:, [0, 2]]).astype(np.float32).ravel())
            ob = bpy.data.objects.new(key, me)
            bpy.context.scene.collection.objects.link(ob)
            path = os.path.join(out, key + ".glb")
            bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_materials="NONE", export_yup=True)
            edges = np.sort(np.concatenate([q[:, [i, (i + 1) % 4]] for i in range(4)]), axis=1)
            counts = np.unique(edges, axis=0, return_counts=True)[1]
            manifest[key] = {
                "cells": cells.astype(int).tolist(), "head": 0, "unit": "1 = board cell", "pivot": "head cell centre on the board plane",
                "vertices": len(p), "triangles": len(q) * 2, "watertight": bool((counts == 2).all()),
                "max_field_error": float(np.abs(field(p, cells, s["links"])).max()),
                "bounds": [p.min(0).round(4).tolist(), p.max(0).round(4).tolist()], "bytes": os.path.getsize(path),
            }
            m = manifest[key]
            print("CAT", key, m["triangles"], "tris", "closed" if m["watertight"] else "OPEN", f"err {m['max_field_error']:.5f}", m["bounds"])
    json.dump(manifest, open(os.path.join(out, "cats.manifest.json"), "w", encoding="utf-8"), indent=1)


main()
