"""Build our man and woman from MPFB (MakeHuman), each with the pieces of their clothes, into one Blender file.

    blender -b --python build.py -- <humans.blend> [<preview_dir>]

Run it WITHOUT --factory-startup, or the MPFB extension is not there. It needs MPFB 2.0.18 with the MakeHuman
system assets pack. Body, rig and hair are theirs (CC0), shaped by presets/*.json; clothes and brows are made here.

Every piece is an object of its own, skinned to the body's game_engine rig, so that clothes can be exchanged:
outfits.json says which are worn together, and export_fbx.py joins them. Colours are linear vertex colours with
the part they belong to in eighths in their alpha, which the client tints for each person.
"""
import importlib
import json
import math
import os
import sys

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
HEIGHT = 1.745  # of everyone full grown; the client sizes people by it (FigureLook)
SKIN, HAIR, TOP, SKIRT, BELT, EYE = range(6)
COLOURS = {SKIN: (0.42, 0.24, 0.15), HAIR: (0.025, 0.016, 0.011), TOP: (0.16, 0.09, 0.045), SKIRT: (0.30, 0.20, 0.10), BELT: (0.33, 0.24, 0.09), EYE: (0.62, 0.58, 0.52)}
IRIS = (0.03, 0.017, 0.01)


def mpfb(module, name):
    return getattr(importlib.import_module(f"bl_ext.blender_org.mpfb.services.{module}"), name)


def smooth(a, b, x):
    t = min(max((x - a) / (b - a), 0), 1)
    return t * t * (3 - 2 * t)


def triangles(obj):
    return sum(len(p.vertices) - 2 for p in obj.data.polygons)


def apply(obj, kind, **settings):
    m = obj.modifiers.new("m", kind)
    for k, v in settings.items():
        setattr(m, k, v)
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.modifier_move_to_index(modifier=m.name, index=0)
    bpy.ops.object.modifier_apply(modifier=m.name)


def copy_of(obj, name):
    copy = obj.copy()
    copy.data = obj.data.copy()
    copy.name = copy.data.name = name
    bpy.context.scene.collection.objects.link(copy)
    copy.modifiers.clear()
    copy.parent = None
    return copy


def cut(obj, drop):
    """Take away the vertices for which drop says so."""
    b = bmesh.new()
    b.from_mesh(obj.data)
    bmesh.ops.delete(b, geom=[v for v in b.verts if drop(v)], context="VERTS")
    b.to_mesh(obj.data)
    b.free()


def trim(obj, point, normal):
    """Keep what is on the side of the plane that the normal points to."""
    b = bmesh.new()
    b.from_mesh(obj.data)
    bmesh.ops.bisect_plane(b, geom=b.verts[:] + b.edges[:] + b.faces[:], plane_co=point, plane_no=normal, clear_inner=True)
    b.to_mesh(obj.data)
    b.free()


def paint(obj, part, colour=None):
    """Colour by vertex place, or all the same."""
    mesh = obj.data
    for a in list(mesh.color_attributes):
        mesh.color_attributes.remove(a)
    layer = mesh.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    for p in mesh.polygons:
        for i in p.loop_indices:
            rgb = colour(p, mesh.vertices[mesh.loops[i].vertex_index].co) if colour else COLOURS[part]
            layer.data[i].color = (*rgb, part / 8)
    mesh.color_attributes.active_color = layer
    mesh.materials.clear()


def grained(part, strength, scale):
    """Uneven like hide or fur."""
    def pick(_, co):
        n = math.sin(co.x * scale + 1.7) * math.sin(co.z * scale * 0.8) * math.sin(co.y * scale * 1.1 + 0.6)
        return tuple(c * (1 + strength * n) for c in COLOURS[part])
    return pick


def new_mesh(name, verts, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def weigh(obj, shares):
    obj.vertex_groups.clear()
    for i, share in enumerate(shares):
        for bone, w in share.items():
            if w > 0.005:
                (obj.vertex_groups.get(bone) or obj.vertex_groups.new(name=bone)).add([i], w, "REPLACE")


class Human:
    def __init__(self, sex):
        self.sex = sex
        with open(os.path.join(HERE, "presets", f"{sex.lower()}.json")) as f:
            self.preset = json.load(f)
        self.humans, self.targets, self.places = mpfb("humanservice", "HumanService"), mpfb("targetservice", "TargetService"), mpfb("locationservice", "LocationService")
        self.pieces = {}
        first = self.base(0.1)
        scale = 0.1 * HEIGHT / self.tall(first)
        bpy.data.objects.remove(first)
        base = self.base(scale)
        self.rig = self.humans.add_builtin_rig(base, "game_engine")
        self.rig.name = self.rig.data.name = f"{sex}_Rig"
        self.bones = {b.name for b in self.rig.data.bones}
        self.make_body(base)
        self.make_eyes(base)
        self.make_hair(base)
        self.make_brows()
        bpy.data.objects.remove(base)
        self.dress()
        self.finish()

    def base(self, scale):
        macro = self.targets.get_default_macro_info_dict()
        macro.update(self.preset["macro"])
        base = self.humans.create_human(scale=scale, feet_on_ground=True, macro_detail_dict=macro)
        for target, weight in self.preset["targets"].items():
            self.targets.load_target(base, os.path.join(self.places.get_mpfb_data("targets"), target + ".target.gz"), weight=weight)
        self.targets.bake_targets(base)
        return base

    @staticmethod
    def tall(base):
        # The body comes first in the base mesh; its helpers follow.
        z = [v.co.z for v in base.data.vertices[:13380]]
        return max(z) - min(z)

    def asset(self, base, folder, name, ending, kind):
        return self.humans.add_mhclo_asset(os.path.join(self.places.get_user_data(folder), name, name + ending), base, asset_type=kind, subdiv_levels=0, material_type="NONE", import_subrig=False)

    def bone(self, name):
        return self.rig.data.bones[name].head_local

    def keep_bones(self, obj):
        for g in list(obj.vertex_groups):
            if g.name not in self.bones:
                obj.vertex_groups.remove(g)

    def make_body(self, base):
        proxy = self.asset(base, "proxymeshes", self.preset["proxy"], ".proxy", "Proxymeshes")
        self.fine = copy_of(proxy, "fine")
        bpy.data.objects.remove(proxy)
        self.keep_bones(self.fine)
        apply(self.fine, "SUBSURF", levels=1)
        mesh = self.fine.data
        self.shares = []
        names = [g.name for g in self.fine.vertex_groups]
        for v in mesh.vertices:
            total = sum(g.weight for g in v.groups) or 1
            self.shares.append({names[g.group]: g.weight / total for g in v.groups})
        arm = ("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")
        self.arms = [sum(w for n, w in s.items() if n.startswith(arm)) for s in self.shares]
        faces = [tuple(p.vertices) for p in mesh.polygons]
        points = [v.co.copy() for v in mesh.vertices]
        self.skin = BVHTree.FromPolygons(points, faces)
        self.trunk_faces = [f for f in faces if all(self.arms[i] < 0.3 for i in f)]
        self.trunk = BVHTree.FromPolygons(points, self.trunk_faces)

        body = copy_of(self.fine, "Body")
        fine = body.vertex_groups.new(name="fine")
        eye = self.bone("head").z + 0.05
        for v in body.data.vertices:
            share = self.shares[v.index]
            finger = sum(w for n, w in share.items() if n.startswith(arm[3:]))
            face = share.get("head", 0) > 0.5 and v.co.y < self.bone("head").y - 0.02
            fine.add([v.index], 0.15 if face or finger > 0.3 else 1, "REPLACE")
        apply(body, "DECIMATE", ratio=min(1, self.preset["body_triangles"] / triangles(body)), vertex_group="fine", vertex_group_factor=0.5, use_symmetry=True, symmetry_axis="X")
        self.keep_bones(body)
        paint(body, SKIN)
        # A plain cloth beneath, for when they sit.
        low, high = self.bone("thigh_l").z - 0.15, self.bone("spine_01").z - 0.015
        layer = body.data.color_attributes["Col"]
        for p in body.data.polygons:
            if low < p.center.z and all(body.data.vertices[i].co.z < high and self.arms_near(body.data.vertices[i].co) < 0.3 for i in p.vertices):
                for i in p.loop_indices:
                    layer.data[i].color = (*(c * 0.6 for c in COLOURS[SKIRT]), SKIRT / 8)
        self.pieces["Body"] = body

    def arms_near(self, point):
        hit = self.skin.find_nearest(point)
        return max(self.arms[i] for i in self.fine.data.polygons[hit[2]].vertices)

    def make_eyes(self, base):
        eyes = copy_of(base, "Eyes")
        groups = {eyes.vertex_groups[f"helper-{s}-eye"].index for s in "lr"}
        held = {v.index for v in eyes.data.vertices if any(g.group in groups and g.weight > 0 for g in v.groups)}
        cut(eyes, lambda v: v.index not in held)
        left = [v.co for v in eyes.data.vertices if v.co.x > 0]
        self.eye = sum(left, Vector()) / len(left)
        front = min(v.y for v in left)

        def pick(p, _):
            off = Vector((abs(p.center.x) - self.eye.x, p.center.z - self.eye.z)).length
            return IRIS if p.center.y < front + 0.006 and off < 0.0075 else COLOURS[EYE]
        paint(eyes, EYE, pick)
        weigh(eyes, [{"head": 1}] * len(eyes.data.vertices))
        self.pieces["Eyes"] = eyes

    def make_hair(self, base):
        made = self.asset(base, "hair", self.preset["hair"], ".mhclo", "Hair")
        hair = copy_of(made, "Hair")
        bpy.data.objects.remove(made)
        apply(hair, "DECIMATE", ratio=min(1, self.preset["hair_triangles"] / triangles(hair)))
        # What hangs below the skull goes partly with the neck and the back.
        low, high = self.bone("neck_01").z, self.bone("head").z
        shares = []
        for v in hair.data.vertices:
            neck = 0.75 * smooth(high + 0.02, low + 0.02, v.co.z)
            back = neck * smooth(low + 0.03, low - 0.10, v.co.z)
            shares.append({"head": 1 - neck, "neck_01": neck - back, "spine_03": back})
        weigh(hair, shares)
        paint(hair, HAIR)
        self.pieces["Hair"] = hair

    def make_brows(self):
        verts, faces, thick = [], [], self.preset["brow"]
        for side in (1, -1):
            first = len(verts)
            for i in range(5):
                t = i / 4
                x, z = side * (self.eye.x + (t - 0.45) * 0.046), self.eye.z + 0.021 + 0.005 * math.sin(math.pi * min(t * 1.3, 1)) - 0.004 * t
                for up in (-0.0035, 0.0035):
                    hit = self.skin.ray_cast(Vector((x, self.eye.y - 0.2, z + up * thick * (1 - 0.5 * t))), Vector((0, 1, 0)))[0]
                    verts.append(hit + Vector((0, -0.002, 0)))
            for i in range(4):
                q = [first + 2 * i, first + 2 * i + 2, first + 2 * i + 3, first + 2 * i + 1]
                faces.append(q if side > 0 else q[::-1])
        brows = new_mesh("Brows", verts, faces)
        weigh(brows, [{"head": 1}] * len(verts))
        paint(brows, HAIR)
        self.pieces["Brows"] = brows

    # ---- clothes

    def share_at(self, point):
        """How the body's bones hold the skin nearest to here, leaving out the arms."""
        hit = self.trunk.find_nearest(point)
        face = self.trunk_faces[hit[2]]
        near = {}
        for i in face:
            w = 1 / ((self.fine.data.vertices[i].co - hit[0]).length + 1e-4)
            for bone, s in self.shares[i].items():
                near[bone] = near.get(bone, 0) + w * s
        total = sum(near.values())
        return {b: w / total for b, w in near.items()}

    def ring_cloth(self, name, part, high, low, rows, flare, gap, hem, colour=None, around=28, thick=0.006, bound=False):
        """A cloth around the body that keeps clear of it: it hangs from the hips, or is bound and stretched from one rise to the next."""
        middle = Vector((0, self.bone("pelvis").y + 0.01, 0))
        verts, shares, wide = [], [], [0.0] * around
        reach = []
        for r in range(rows + 1):
            for a in range(around):
                angle = 2 * math.pi * a / around
                way = Vector((math.sin(angle), -math.cos(angle), 0))
                z = high - (high - low) * hem(angle, r / rows) * r / rows
                at = middle + Vector((0, 0, z))
                hit = self.trunk.ray_cast(at + way * 0.6, -way, 0.6)
                out = (hit[0] - at).length if hit[0] else 0
                wide[a] = max(wide[a] + flare / rows, out + gap)
                reach.append((at, way, out + gap if bound else wide[a]))
        widths = [w for _, _, w in reach]
        if bound:
            def beside(i, far):
                r, a = divmod(i, around)
                return [widths[q * around + (a + d) % around] for q in range(max(0, r - 1), min(rows, r + 1) + 1) for d in range(-far, far + 1)]
            widths = [max(beside(i, 2)) for i in range(len(widths))]
            for _ in range(3):
                widths = [sum(near) / len(near) for near in (beside(i, 1) for i in range(len(widths)))]
        for (at, way, _), w in zip(reach, widths):
            verts.append(at + way * w)
            shares.append(self.share_at(verts[-1]))
        # Even out, so that it folds rather than tears between the two legs.
        for _ in range(6):
            even = []
            for i, own in enumerate(shares):
                r, a = divmod(i, around)
                near = [own, own, shares[r * around + (a + 1) % around], shares[r * around + (a - 1) % around]]
                near += [shares[(r + d) * around + a] for d in (-1, 1) if 0 <= r + d <= rows]
                even.append({b: sum(n.get(b, 0) for n in near) / len(near) for b in set().union(*near)})
            shares = even
        faces = [(r * around + a, (r + 1) * around + a, (r + 1) * around + (a + 1) % around, r * around + (a + 1) % around) for r in range(rows) for a in range(around)]
        obj = new_mesh(name, verts, faces)
        weigh(obj, shares)
        if thick:
            apply(obj, "SOLIDIFY", thickness=thick, offset=1)
        paint(obj, part, colour)
        self.pieces[name] = obj

    def skin_cloth(self, name, part, planes, gap, thick, limit, colour, shaggy=0):
        """A cloth cut from the body's own skin and raised from it, so that it moves as the skin does."""
        obj = copy_of(self.fine, name)
        for point, normal in planes:
            trim(obj, Vector(point), Vector(normal).normalized())
        # One piece only: the largest.
        b = bmesh.new()
        b.from_mesh(obj.data)
        left, best = set(b.verts), []
        while left:
            group, stack = [], [left.pop()]
            while stack:
                v = stack.pop()
                group.append(v)
                for e in v.link_edges:
                    o = e.other_vert(v)
                    if o in left:
                        left.remove(o)
                        stack.append(o)
            best = max(best, group, key=len)
        inside = set(best)
        bmesh.ops.delete(b, geom=[v for v in b.verts if v not in inside], context="VERTS")
        b.normal_update()
        for v in b.verts:
            rough = shaggy * math.sin(v.co.x * 210) * math.sin(v.co.y * 170 + 1) * math.sin(v.co.z * 190 + 2)
            v.co += v.normal * (gap + rough)
            if v.is_boundary and shaggy:
                v.co.z += 2.5 * shaggy * math.sin(v.co.x * 260 + v.co.y * 310)
        b.to_mesh(obj.data)
        b.free()
        if triangles(obj) > limit:
            apply(obj, "DECIMATE", ratio=limit / triangles(obj))
        apply(obj, "SOLIDIFY", thickness=thick, offset=1)
        self.keep_bones(obj)
        paint(obj, part, colour)
        self.pieces[name] = obj

    def dress(self):
        waist = self.bone("spine_01").z + 0.02
        hide, fur, fibre = grained(SKIRT, 0.12, 45), grained(TOP, 0.45, 120), grained(BELT, 0.25, 160)

        def flaps(angle, down):
            # Longer before and behind, shorter over the thighs, with a torn edge.
            torn = 0.05 * math.sin(angle * 11) + 0.03 * math.sin(angle * 5 + 1) if down == 1 else 0
            return 0.64 + 0.36 * abs(math.cos(angle)) ** 1.5 + torn

        def wrapped(angle, down):
            # One edge laid over the other at the left hip, where it rises.
            torn = 0.025 * math.sin(angle * 7) + 0.015 * math.sin(angle * 12 + 1) if down == 1 else 0
            return 1 - 0.16 * math.exp(-((angle - 0.9) / 0.35) ** 2) + torn

        if self.sex == "Male":
            self.ring_cloth("Loincloth", SKIRT, waist, waist - 0.40, 7, 0.03, 0.013, flaps, hide)
            arm = self.bone("upperarm_l")
            # Over the left shoulder, down to the ribs on the right.
            self.skin_cloth("ShoulderWrap", TOP, [((0.0, 0, arm.z - 0.10), (0.62, 0, 0.78)), ((arm.x + 0.075, 0, arm.z - 0.06), (-0.8, 0, 0.6)), ((0, 0, self.bone("neck_01").z - 0.012), (0.12, 0, -1))],
                            0.014, 0.010, 300, fur, shaggy=0.006)
        else:
            self.ring_cloth("WrapSkirt", SKIRT, waist, waist - 0.46, 8, 0.035, 0.013, wrapped, hide)
            armpit = self.bone("upperarm_l").z - 0.085
            self.ring_cloth("ChestWrap", TOP, armpit, armpit - 0.185, 5, 0, 0.008, lambda *_: 1, grained(TOP, 0.12, 45), bound=True)
        self.ring_cloth("Belt", BELT, waist + 0.005, waist - 0.033, 1, 0, 0.022, lambda *_: 1, fibre, thick=0.008)

    def finish(self):
        home = bpy.data.collections.new(self.sex)
        bpy.context.scene.collection.children.link(home)
        self.rig.location = (0, 0, 0)
        bpy.data.objects.remove(self.fine)
        for obj in [self.rig, *self.pieces.values()]:
            for c in list(obj.users_collection):
                c.objects.unlink(obj)
            home.objects.link(obj)
        for name, obj in self.pieces.items():
            obj.name = obj.data.name = f"{self.sex}_{name}"
            obj.parent = self.rig
            bpy.ops.object.select_all(action="DESELECT")
            bpy.context.view_layer.objects.active = obj
            obj.select_set(True)
            bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
            bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
            bpy.ops.object.shade_smooth()
            obj.modifiers.clear()
            obj.modifiers.new("Armature", "ARMATURE").object = self.rig
        print(self.sex, "triangles", {n: triangles(o) for n, o in self.pieces.items()}, "all", sum(map(triangles, self.pieces.values())))


def preview(folder):
    scene = bpy.context.scene
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.color_type = "VERTEX"
    for sex, x in (("Male", -0.65), ("Female", 0.65)):
        bpy.data.objects[f"{sex}_Rig"].location.x = x
    for name, middle, size, shape, angles in (("bodies", 0.88, 2.9, (1400, 900), (0, 35, 180)), ("heads", 1.56, 1.75, (1400, 420), (0, 35, 90, 180))):
        for angle in angles:
            a = math.radians(angle)
            # Turn the people, not the camera, or one would stand before the other.
            for sex in ("Male", "Female"):
                bpy.data.objects[f"{sex}_Rig"].rotation_euler.z = -a
            cam.location, cam.rotation_euler = (0, -6, middle), (math.pi / 2, 0, 0)
            cam.data.ortho_scale = size
            scene.render.resolution_x, scene.render.resolution_y = shape
            scene.render.filepath = os.path.join(folder, f"{name}-{angle}.png")
            bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(cam)
    for sex in ("Male", "Female"):
        rig = bpy.data.objects[f"{sex}_Rig"]
        rig.location.x = rig.rotation_euler.z = 0


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    for sex in ("Male", "Female"):
        Human(sex)
    if len(args) > 1:
        preview(args[1])
    bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(args[0]), compress=True)
