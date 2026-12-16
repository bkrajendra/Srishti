"""Builds the Unity client's stones, boulders, outcrops and cliffs. Own work, no outside sources.

    blender --background --factory-startup --python assets/blender/rocks/build.py

Writes apps/unity/Assets/Srishti/Art/Models/Rocks/Rocks.fbx: three shapes of every kind, in versions
0 (near) to 2 (far). Rocks have no pictures of their own; the shader lays the ground's rock over them.

Sizes are in metres. The origin is where a rock meets the ground; part of it lies below. An outcrop's or
a cliff's back is towards -Y, to be turned into the slope.
Vertex colours: red is open sky, green how much an edge sticks out (0.5 is flat).
"""
import math
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector, noise
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

OUT = Path(__file__).resolve().parents[3] / "apps/unity/Assets/Srishti/Art/Models/Rocks"
scene = bpy.context.scene

# size: half widths along x, y and height; cuts: flat faces, and how far in they cut; round: how worn the
# edges are; rough: large and small bumps; blocks: width and height of the blocks it breaks into, and how far they stick out;
# upright: how steep the faces stand; sunk: share below ground; triangles: of each version.
KINDS = {
    "Cobble": dict(size=(0.21, 0.17, 0.13), cuts=(5, 0.95), round=14, rough=(0.1, 0.0), blocks=None, upright=0, sunk=0.35, triangles=(160, 60, 20)),
    "Stone": dict(size=(0.3, 0.24, 0.22), cuts=(12, 0.72), round=22, rough=(0.1, 0.03), blocks=None, upright=0, sunk=0.3, triangles=(220, 70, 24)),
    "Boulder": dict(size=(1.15, 0.95, 0.9), cuts=(13, 0.62), round=40, rough=(0.12, 0.012), blocks=None, upright=0.1, sunk=0.3, triangles=(1500, 300, 60)),
    "Outcrop": dict(size=(5.2, 4.2, 5.0), cuts=(17, 0.66), round=34, rough=(0.16, 0.008), blocks=(2.6, 2.4, 0.26), upright=0.5, sunk=0.42, triangles=(5000, 900, 140)),
    "Cliff": dict(size=(8.5, 4.5, 10.0), cuts=(22, 0.7), round=40, rough=(0.16, 0.006), blocks=(3.6, 5.2, 0.45), upright=0.85, sunk=0.45, triangles=(8000, 1300, 180)),
}


def fractal(p, octaves):
    return noise.fractal(Vector(p), 1.0, 2.0, octaves, noise_basis="PERLIN_ORIGINAL")


def unit_rows(v):
    return v / np.maximum(np.linalg.norm(v, axis=1), 1e-9)[:, None]


def shape(name, number, how):
    """A fine mesh, as corner positions and triangles."""
    rng = np.random.default_rng(sum(map(ord, name)) * 10 + number)
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=7 if how["blocks"] else 6, radius=1)
    thing = bpy.context.object
    mesh = thing.data
    d = np.empty(len(mesh.vertices) * 3)
    mesh.vertices.foreach_get("co", d)
    d = d.reshape(-1, 3)
    d /= np.linalg.norm(d, axis=1)[:, None]

    count, depth = how["cuts"]
    n = rng.normal(size=(count, 3))
    # Steep faces, for rock that stands.
    n[:, 2] *= 1 - 0.85 * how["upright"]
    n /= np.linalg.norm(n, axis=1)[:, None]
    away = rng.uniform(depth, 1.05, count)
    if how["upright"]:
        # A top that leans a little, so the rock ends in a ledge.
        n = np.vstack([n, (rng.normal(0, 0.22), rng.normal(0.1, 0.15), 1)])
        n[-1] /= np.linalg.norm(n[-1])
        away = np.append(away, rng.uniform(0.72, 0.85))
    # The nearest face along each direction, with edges worn by a soft minimum.
    facing = np.maximum(d @ n.T, 1e-3) / away
    worn = how["round"]
    r = 1 / (np.sum(facing ** worn, axis=1) + 0.86 ** worn) ** (1 / worn)
    p = d * r[:, None]

    big, small = how["rough"]
    offset = rng.uniform(-50, 50, 3)
    size = np.array(how["size"])
    q = p * size / size.max()
    bumps = np.array([fractal(v * 1.5 + offset, 3) for v in q])
    out = 1 + big * bumps
    if small:
        # Cracks: sharp valleys where noise changes sign.
        cracks = np.array([abs(fractal(v * 3.4 + offset * 1.3, 3)) for v in q])
        out -= small * 2.5 * np.clip(1 - cracks / 0.12, 0, 1) ** 2
    p = p * out[:, None] * size
    if how["blocks"]:
        # Rock breaks along joints into blocks; some stand out and some have gone.
        wide, thick, sticks = how["blocks"]
        lean = rng.normal(0, 0.12, 2)
        along = unit_rows(p * (1, 1, 0.25))
        move = np.empty(len(p))
        for i, v in enumerate(p):
            wave = fractal(v * 0.15 + offset, 2) * 0.5
            at = Vector((v[0] / wide + wave, v[1] / wide - wave, (v[2] + v[:2] @ lean) / thick + wave)) + Vector(offset)
            near, points = noise.voronoi(at)
            own = noise.cell(points[0] * 7.31)
            edge = min((near[1] - near[0]) / 0.1, 1)
            move[i] = sticks * (own * 2 - 1) * (edge * edge * (3 - 2 * edge)) - sticks * 0.35 * (1 - edge)
        p += along * move[:, None]
    low, high = p[:, 2].min(), p[:, 2].max()
    p[:, 2] -= low + (high - low) * how["sunk"]
    mesh.vertices.foreach_set("co", p.ravel())
    mesh.update()
    return thing


def facts(thing):
    """Open sky, how far edges stick out, and the fine normals, for each corner of the fine mesh."""
    mesh = thing.data
    n = len(mesh.vertices)
    p, normal = np.empty(n * 3), np.empty(n * 3)
    mesh.vertices.foreach_get("co", p)
    mesh.vertices.foreach_get("normal", normal)
    p, normal = p.reshape(-1, 3), normal.reshape(-1, 3)
    ends = np.empty(len(mesh.edges) * 2, int)
    mesh.edges.foreach_get("vertices", ends)
    ends = ends.reshape(-1, 2)
    size = np.ptp(p[:, 0])
    smooth = p.copy()
    for _ in range(24):
        total, count = np.zeros_like(p), np.zeros(n)
        for a, b in ((0, 1), (1, 0)):
            np.add.at(total, ends[:, a], smooth[ends[:, b]])
            np.add.at(count, ends[:, a], 1)
        smooth = total / count[:, None]
    sticks = np.sum((p - smooth) * normal, axis=1) / size
    return p, normal, np.clip(0.5 + sticks * 45, 0, 1)


def directions(count):
    k = np.arange(count) + 0.5
    z = 1 - 2 * k / count
    a = math.pi * (1 + 5 ** 0.5) * k
    s = np.sqrt(1 - z * z)
    return np.stack([np.cos(a) * s, np.sin(a) * s, z], 1)


RAYS = directions(96)


def open_sky(tree, p, n, size):
    """Share of the light from around that reaches a place; the ground stops none but gives half."""
    got = total = 0.0
    start = Vector(p + n * size * 0.004)
    for ray in RAYS:
        facing = float(ray @ n)
        if facing <= 0.05:
            continue
        total += facing
        if tree.ray_cast(start, Vector(ray), size * 0.6)[0] is None:
            got += facing * (1 if ray[2] > -0.1 else 0.6)
    return got / max(total, 1e-6)


def version(fine, name, triangles, p, normal, edges, finder, tree):
    thing = fine.copy()
    thing.data = fine.data.copy()
    thing.name = name
    scene.collection.objects.link(thing)
    less = thing.modifiers.new("less", "DECIMATE")
    less.ratio = triangles / len(thing.data.polygons)
    bpy.context.view_layer.objects.active = thing
    bpy.ops.object.modifier_apply(modifier=less.name)
    mesh = thing.data
    mesh.name = name
    colours, normals = [], []
    size = np.ptp(p[:, 0])
    # Coarse versions take the average of more of the fine mesh.
    near = {0: 5, 1: 16, 2: 60}[int(name[-1])]
    for v in mesh.vertices:
        picks = [i for _, i, _ in finder.find_n(v.co, near)]
        n = normal[picks].mean(0)
        n /= max(np.linalg.norm(n), 1e-6)
        normals.append(tuple(n))
        colours.append((open_sky(tree, np.array(v.co), n, size), edges[picks].mean(), 0, 1))
    mesh.color_attributes.new("Col", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.asarray(colours, np.float32).ravel())
    mesh.shade_smooth()
    mesh.normals_split_custom_set_from_vertices(normals)
    print(f"{name}: {len(mesh.polygons)} triangles, {len(mesh.vertices)} corners, size {tuple(round(x, 2) for x in thing.dimensions)}")
    return thing


def main():
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    made = []
    for kind, how in KINDS.items():
        for number in range(3):
            name = f"{kind}_{'ABC'[number]}"
            fine = shape(kind, number, how)
            p, normal, edges = facts(fine)
            finder = KDTree(len(p))
            for i, v in enumerate(p):
                finder.insert(v, i)
            finder.balance()
            tree = BVHTree.FromObject(fine, bpy.context.evaluated_depsgraph_get())
            for v, triangles in enumerate(how["triangles"]):
                made.append(version(fine, f"{name}_{v}", triangles, p, normal, edges, finder, tree))
            bpy.data.objects.remove(fine)

    bpy.ops.object.select_all(action="DESELECT")
    for thing in made:
        thing.select_set(True)
    OUT.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.fbx(
        filepath=str(OUT / "Rocks.fbx"), use_selection=True, object_types={"MESH"}, use_mesh_modifiers=False,
        mesh_smooth_type="OFF", colors_type="LINEAR", bake_space_transform=True, axis_forward="-Z", axis_up="Y",
        apply_scale_options="FBX_SCALE_UNITS", bake_anim=False, add_leaf_bones=False, path_mode="STRIP")


main()
