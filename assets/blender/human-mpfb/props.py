"""Make the things people carry and work with, all modelled here, into Props.fbx for the Unity client.

    blender -b --factory-startup --python props.py -- <out_dir> [<preview.png>]

Tools have their grip at the origin, the haft along Z and the edge to the front (-Y). Loads stand on the origin and
are about WIDE across, so that the same hands fit all of them. The clips (actions.py) move them by the bones
hold_r, hold_l and hold_head; which thing goes where the client decides (HumanActions in Srishti.Core).
"""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

WIDE = 0.26
WOOD, BARK, CUT = (0.20, 0.12, 0.06), (0.11, 0.07, 0.04), (0.42, 0.29, 0.15)
STONE, FLINT, CLAY, FIRED = (0.25, 0.24, 0.22), (0.11, 0.10, 0.10), (0.30, 0.15, 0.08), (0.36, 0.15, 0.07)
FIBRE, HIDE, COPPER, GREEN = (0.36, 0.30, 0.10), (0.24, 0.14, 0.07), (0.62, 0.22, 0.09), (0.08, 0.28, 0.17)
BERRY, LEAF = (0.36, 0.02, 0.04), (0.08, 0.18, 0.03)


class Thing:
    def __init__(self, name):
        self.name, self.mesh = name, bmesh.new()
        self.layer = self.mesh.loops.layers.float_color.new("Col")

    def paint(self, faces, colour, uneven=0.18):
        for f in faces:
            for l in f.loops:
                k = 1 + uneven * noise.noise(l.vert.co * 23 + Vector((len(self.name), 0, 0)))
                l[self.layer] = (*(c * k for c in colour), 2 / 8)

    def add(self, verts, colour, smooth=True):
        faces = {f for v in verts for f in v.link_faces}
        for f in faces:
            f.smooth = smooth
        self.paint(faces, colour)
        return faces

    def ball(self, at, size, colour, rough=0.0, detail=2, smooth=True, seed=0):
        verts = bmesh.ops.create_icosphere(self.mesh, subdivisions=detail, radius=1)["verts"]
        for v in verts:
            k = 1 + rough * noise.noise(v.co * 1.6 + Vector((seed, seed * 2, 0)))
            v.co = Vector(at) + Vector((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2])) * k
        return self.add(verts, colour, smooth)

    def rod(self, a, b, ra, rb, colour, ends=None, sides=8, rough=0.0, steps=1):
        a, b = Vector(a), Vector(b)
        turn = Vector((0, 0, 1)).rotation_difference(b - a).to_matrix()
        rings = []
        for s in range(steps + 1):
            t = s / steps
            off = Vector((noise.noise(Vector((t * 3, a.x * 9, 1))), noise.noise(Vector((t * 3, a.x * 9, 7))), 0)) * rough * (0 if s in (0, steps) else 1)
            r = ra + (rb - ra) * t
            rings.append([self.mesh.verts.new(a.lerp(b, t) + turn @ (Vector((math.cos(i * math.tau / sides) * r, math.sin(i * math.tau / sides) * r, 0)) + off)) for i in range(sides)])
        faces = [self.mesh.faces.new((p[i], p[(i + 1) % sides], q[(i + 1) % sides], q[i])) for p, q in zip(rings, rings[1:]) for i in range(sides)]
        for f in faces:
            f.smooth = True
        self.paint(faces, colour)
        self.paint([self.mesh.faces.new(rings[0][::-1]), self.mesh.faces.new(rings[-1])], ends or colour)

    def ring(self, at, radius, thick, colour, normal=(0, 0, 1), sides=12, squash=1.0):
        turn = Vector((0, 0, 1)).rotation_difference(Vector(normal)).to_matrix()
        grid = [[self.mesh.verts.new(Vector(at) + turn @ Vector(((radius + thick * math.cos(b)) * math.cos(a), (radius + thick * math.cos(b)) * math.sin(a) * squash, thick * math.sin(b))))
                 for b in (k * math.tau / 5 for k in range(5))] for a in (i * math.tau / sides for i in range(sides))]
        faces = [self.mesh.faces.new((grid[i][k], grid[(i + 1) % sides][k], grid[(i + 1) % sides][(k + 1) % 5], grid[i][(k + 1) % 5])) for i in range(sides) for k in range(5)]
        for f in faces:
            f.smooth = True
        self.paint(faces, colour)

    def lathe(self, outline, colour, sides=14):
        rings = [[self.mesh.verts.new((math.cos(i * math.tau / sides) * r, math.sin(i * math.tau / sides) * r, z)) for i in range(sides)] for r, z in outline]
        faces = [self.mesh.faces.new((p[i], p[(i + 1) % sides], q[(i + 1) % sides], q[i])) for p, q in zip(rings, rings[1:]) for i in range(sides)]
        faces += [self.mesh.faces.new(rings[0][::-1]), self.mesh.faces.new(rings[-1])]
        for f in faces:
            f.smooth = True
        self.paint(faces, colour, 0.3)

    def finish(self):
        mesh = bpy.data.meshes.new(self.name)
        self.mesh.to_mesh(mesh)
        self.mesh.free()
        mesh.color_attributes.active_color = mesh.color_attributes["Col"]
        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        print("PROP", self.name, sum(len(p.vertices) - 2 for p in mesh.polygons), "triangles", [round(x, 2) for x in obj.dimensions])
        return obj


def logs():
    t = Thing("Logs")
    for k, (x, z, r) in enumerate(((-0.075, 0.045, 0.045), (0.02, 0.05, 0.05), (0.095, 0.04, 0.038), (-0.03, 0.128, 0.044), (0.055, 0.125, 0.04), (0.01, 0.198, 0.036))):
        long = 0.43 + 0.05 * math.sin(k * 2.3)
        t.rod((x, -long, z), (x + 0.01 * math.sin(k), long, z), r, r * 0.88, BARK if k % 2 else WOOD, CUT, 7, 0.012, 3)
    for y in (-0.22, 0.22):
        t.ring((0.008, y, 0.112), 0.125, 0.010, FIBRE, (0, 1, 0), 12, 1.0)
    return t


def stone(name="Stone", specks=False):
    t = Thing(name)
    faces = t.ball((0, 0, 0.095), (0.145, 0.16, 0.115), STONE, 0.35, 2, False, 3)
    for v in t.mesh.verts:
        v.co.z = max(v.co.z, 0)
    if specks:
        rng = random.Random(4)
        t.paint([f for f in faces if rng.random() < 0.3], GREEN)
    return t


def clay():
    t = Thing("Clay")
    t.ball((0, 0, 0.08), (0.14, 0.15, 0.10), CLAY, 0.22, 2, True, 9)
    t.ball((0.02, -0.02, 0.165), (0.085, 0.09, 0.06), CLAY, 0.3, 2, True, 5)
    for v in t.mesh.verts:
        v.co.z = max(v.co.z, 0)
    return t


def pot():
    t = Thing("Pot")
    t.lathe([(0.055, 0), (0.105, 0.045), (0.132, 0.11), (0.122, 0.175), (0.08, 0.215), (0.072, 0.235), (0.092, 0.262), (0.080, 0.262), (0.060, 0.232), (0.055, 0.20)], FIRED)
    return t


def bundle():
    # A hide tied up around what is in it.
    t = Thing("Bundle")
    t.ball((0, 0, 0.10), (0.145, 0.15, 0.115), HIDE, 0.25, 2, True, 2)
    t.ball((0, 0, 0.245), (0.055, 0.06, 0.04), HIDE, 0.6, 1, True, 6)
    t.ring((0, 0, 0.212), 0.036, 0.011, FIBRE)
    for v in t.mesh.verts:
        v.co.z = max(v.co.z, 0)
    return t


def hammerstone():
    t = Thing("Hammerstone")
    t.ball((0, 0, 0), (0.036, 0.040, 0.052), STONE, 0.2, 2, True, 1)
    return t


def core():
    t = Thing("Core")
    t.ball((0, 0, 0), (0.055, 0.065, 0.045), FLINT, 0.7, 1, False, 8)
    return t


def edge(t, outline, thick, at, colour):
    """A blade in the plane of haft and edge: thick in its middle, sharp around."""
    rim = [t.mesh.verts.new((0, y, z)) for y, z in outline]
    sides = [t.mesh.verts.new((s * thick, at[0], at[1])) for s in (1, -1)]
    faces = []
    for a, b in zip(rim, rim[1:] + rim[:1]):
        faces += [t.mesh.faces.new((a, b, sides[0])), t.mesh.faces.new((b, a, sides[1]))]
    t.paint(faces, colour, 0.35)


def flake():
    t = Thing("StoneTool")
    edge(t, [(0.02, -0.035), (0.024, 0.02), (0.012, 0.07), (-0.004, 0.105), (-0.026, 0.06), (-0.030, 0.0), (-0.016, -0.04)], 0.013, (0.0, 0.015), FLINT)
    return t


def axe(name, colour, long):
    t = Thing(name)
    t.rod((0, 0.004, -0.09), (0, 0, 0.56), 0.0165, 0.019, WOOD, CUT, 7, 0.01, 4)
    z = 0.50
    edge(t, [(0.055, z - 0.02), (0.055, z + 0.02), (-0.04, z + 0.034), (-long, z + 0.052), (-long - 0.014, z), (-long, z - 0.052), (-0.04, z - 0.034)], 0.024, (-0.02, z), colour)
    for dz in (-0.028, 0, 0.028):
        t.ring((0, 0, z + dz), 0.026, 0.008, FIBRE, (0, 0.35 if dz else -0.35, 1), 8)
    return t


def digging_stick():
    t = Thing("DiggingStick")
    t.rod((0, 0, -0.62), (0, 0, 0.42), 0.0175, 0.0155, WOOD, CUT, 7, 0.018, 5)
    t.rod((0, 0, -0.62), (0, -0.006, -0.78), 0.0175, 0.004, (0.05, 0.035, 0.025), None, 7)
    return t


def pole():
    t = Thing("Pole")
    t.rod((0, 0, 0), (0, 0, 1.22), 0.036, 0.031, BARK, CUT, 8, 0.02, 4)
    return t


def handful(name, kind):
    t, rng = Thing(name), random.Random(7)
    if kind == "berries":
        for k in range(13):
            a, r = k * 2.4, 0.010 * math.sqrt(k)
            t.ball((r * math.cos(a), r * math.sin(a) * 1.2, 0.012 + 0.02 * (1 - r / 0.04)), (0.0105,) * 3, BERRY, 0, 1, True)
        t.ball((0.02, -0.03, 0.01), (0.026, 0.014, 0.003), LEAF, 0, 1)
    else:
        for k in range(16):
            x, z = rng.uniform(-0.022, 0.022), 0.015 + rng.uniform(-0.012, 0.012)
            bend = rng.uniform(-0.05, 0.05)
            t.rod((x, -0.02, z), (x * 2.6 + bend * 0.3, -0.24 + abs(bend), z + rng.uniform(-0.03, 0.05)), 0.004, 0.001, FIBRE if k % 3 else LEAF, None, 3)
            t.rod((x, -0.02, z), (x * 1.6, 0.13, z - 0.01), 0.004, 0.003, FIBRE, None, 3)
        t.ring((0, 0.02, 0.015), 0.026, 0.005, FIBRE, (0, 1, 0), 8)
    return t


def cord():
    t = Thing("Cord")
    for k in range(3):
        t.ring((0, -0.02, 0.012 * k), 0.055 - 0.004 * k, 0.007, FIBRE, (0.1 * k, 0.1, 1), 12)
    return t


if __name__ == "__main__":
    out, *more = sys.argv[sys.argv.index("--") + 1:]
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    made = [t.finish() for t in (logs(), stone(), stone("Ore", True), clay(), pot(), bundle(), hammerstone(), core(), flake(), axe("StoneAxe", STONE, 0.12),
                                 axe("CopperAxe", COPPER, 0.10), digging_stick(), pole(), handful("Berries", "berries"), handful("Fibre", "fibre"), cord())]
    for o in made:
        o.data.materials.append(bpy.data.materials.get("Human") or bpy.data.materials.new("Human"))
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.fbx(filepath=os.path.join(out, "Props.fbx"), use_selection=True, object_types={"MESH"}, apply_scale_options="FBX_SCALE_ALL", axis_forward="-Z", axis_up="Y",
                             colors_type="LINEAR", mesh_smooth_type="FACE", path_mode="STRIP", bake_anim=False)
    if more:
        scene = bpy.context.scene
        cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
        scene.collection.objects.link(cam)
        scene.camera, cam.data.type, cam.data.ortho_scale = cam, "ORTHO", 3.4
        cam.location, cam.rotation_euler = (3, -3, 2.9), (math.radians(60), 0, math.radians(45))
        for i, o in enumerate(made):
            o.location = Matrix.Rotation(math.radians(45), 3, "Z") @ Vector(((i % 8 - 3.5) * 0.4, (i // 8) * -1.3 + 0.8, 0))
        scene.render.engine = "BLENDER_WORKBENCH"
        scene.display.shading.color_type = "VERTEX"
        scene.render.resolution_x, scene.render.resolution_y = 1600, 900
        scene.render.filepath = more[0]
        bpy.ops.render.render(write_still=True)
