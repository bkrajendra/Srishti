"""Spike: one MPFB (MakeHuman) male in a loincloth, playing the idle and walk of our own human.

    blender -b <srishti-human.blend> --python spike.py -- <out_dir> [<preview_dir>]

Run it WITHOUT --factory-startup, or the MPFB extension is not there. The project is only read, never saved.
The body comes from MPFB's base mesh and targets (CC0); loincloth, belt, hair and brows are made here.
Colours follow ../human/export_fbx.py: linear vertex colours with the part in eighths in their alpha.
"""
import importlib
import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

ARGS = sys.argv[sys.argv.index("--") + 1:]
OUT, PREVIEW = ARGS[0], ARGS[1] if len(ARGS) > 1 else None
HEIGHT = 1.745  # of the human the client has now; FigureLook sizes people by it
BODY_TRIANGLES = 6000
FAR = 0.2  # share of the triangles that the far model keeps, as for the current human
CLIPS = ["idle", "walk"]
SKIN, HAIR, CLOTH, FIBRE = 0, 1, 3, 4
COLOURS = {SKIN: (0.42, 0.24, 0.15), HAIR: (0.025, 0.016, 0.011), CLOTH: (0.30, 0.20, 0.10), FIBRE: (0.33, 0.24, 0.09)}
EYE_WHITE = (0.55, 0.50, 0.42)


def mpfb(module, name):
    return getattr(importlib.import_module(f"bl_ext.blender_org.mpfb.services.{module}"), name)


HumanService, TargetService = mpfb("humanservice", "HumanService"), mpfb("targetservice", "TargetService")
LocationService = mpfb("locationservice", "LocationService")


def smooth(a, b, x):
    t = min(max((x - a) / (b - a), 0), 1)
    return t * t * (3 - 2 * t)


def make_body(scale):
    macro = TargetService.get_default_macro_info_dict()
    macro.update(gender=1.0, age=0.5, muscle=0.62, weight=0.5, proportions=0.65)
    body = HumanService.create_human(scale=scale, feet_on_ground=True, macro_detail_dict=macro)
    # A little larger head and hands read better from afar.
    for target, weight in (("hands/l-hand-scale-incr", 0.5), ("hands/r-hand-scale-incr", 0.5), ("head/head-scale-horiz-incr", 0.35),
                           ("head/head-scale-vert-incr", 0.35), ("head/head-scale-depth-incr", 0.35)):
        TargetService.load_target(body, os.path.join(LocationService.get_mpfb_data("targets"), target + ".target.gz"), weight=weight)
    TargetService.bake_targets(body)
    return body


def body_height(body):
    group = body.vertex_groups["body"].index
    z = [v.co.z for v in body.data.vertices if any(g.group == group for g in v.groups)]
    return max(z) - min(z)


def members(obj, name):
    group = obj.vertex_groups[name].index
    return {v.index for v in obj.data.vertices if any(g.group == group and g.weight > 0 for g in v.groups)}


def keep_only(obj, keep):
    """A copy of obj with only these vertices."""
    copy = obj.copy()
    copy.data = obj.data.copy()
    bpy.context.scene.collection.objects.link(copy)
    copy.modifiers.clear()
    b = bmesh.new()
    b.from_mesh(copy.data)
    b.verts.ensure_lookup_table()
    bmesh.ops.delete(b, geom=[v for v in b.verts if v.index not in keep], context="VERTS")
    b.to_mesh(copy.data)
    b.free()
    return copy


def paint(obj, part, colour=None):
    mesh = obj.data
    for a in list(mesh.color_attributes):
        mesh.color_attributes.remove(a)
    layer = mesh.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    for p in mesh.polygons:
        rgb = colour(p) if colour else None
        for i in p.loop_indices:
            layer.data[i].color = (*COLOURS[part], part / 8) if rgb is None else rgb
    mesh.color_attributes.active_color = layer
    mesh.materials.clear()


def apply(obj, kind, **settings):
    m = obj.modifiers.new("m", kind)
    for k, v in settings.items():
        setattr(m, k, v)
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.modifier_move_to_index(modifier=m.name, index=0)
    bpy.ops.object.modifier_apply(modifier=m.name)


def triangles(obj):
    return sum(len(p.vertices) - 2 for p in obj.data.polygons)


def new_mesh(name, verts, faces, weights):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    for i, shares in enumerate(weights):
        for bone, w in shares.items():
            group = obj.vertex_groups.get(bone) or obj.vertex_groups.new(name=bone)
            group.add([i], w, "REPLACE")
    return obj


def make_skirt(tree, rig, low, high, rows, flare, ragged, name):
    """A cloth around the hips: each ring keeps clear of the body, and it hangs rather than follows the legs."""
    bones = rig.data.bones
    middle, around = Vector((0, bones["pelvis"].head_local.y + 0.01, 0)), 28
    crotch = bones["thigh_l"].head_local.z - 0.06
    verts, weights, radii = [], [], [0.0] * around
    for r in range(rows + 1):
        for a in range(around):
            angle = 2 * math.pi * a / around
            way = Vector((math.sin(angle), -math.cos(angle), 0))
            # Longer flaps before and behind, shorter over the thighs.
            flap = abs(math.cos(angle)) ** 1.5
            drop = (high - low) * ((0.62 + 0.38 * flap) if ragged else 1)
            if ragged and r == rows:
                drop += 0.018 * math.sin(a * 2.4) + 0.012 * math.sin(a * 5.1 + 1)
            z = high - drop * r / rows
            hit = tree.ray_cast(middle + Vector((0, 0, z)) + way * 0.6, -way, 0.6)
            out = (hit[0] - middle - Vector((0, 0, z))).length if hit[0] else 0
            radii[a] = max(radii[a] + flare / rows, out + 0.014)
            verts.append(middle + way * radii[a] + Vector((0, 0, z)))
            leg = 0.75 * smooth(crotch + 0.10, crotch - 0.18, z)
            left = smooth(-0.09, 0.09, way.x * radii[a])
            weights.append({"pelvis": 1 - leg, "thigh_l": leg * left, "thigh_r": leg * (1 - left)})
    faces = [(r * around + a, (r + 1) * around + a, (r + 1) * around + (a + 1) % around, r * around + (a + 1) % around)
             for r in range(rows) for a in range(around)]
    obj = new_mesh(name, verts, faces, weights)
    apply(obj, "SOLIDIFY", thickness=0.006, offset=1)
    return obj


def make_hair(body, eye, rig):
    """A short mop: the scalp, raised and roughened."""
    crown = max(v.co.z for v in body.data.vertices)
    head = rig.data.bones["head"].head_local
    wide = max(abs(v.co.x) for v in body.data.vertices if v.co.z > eye.z + 0.06)

    def line(co):
        # The hair line: high on the brow, down before the ears, low on the nape.
        return eye.z + 0.062 + (head.z - 0.005 - eye.z - 0.062) * smooth(0.15, 1, smooth(eye.y + 0.02, eye.y + 0.10, co.y))

    # Not the ears, which stand out from the head.
    keep = {v.index for v in body.data.vertices if v.co.z > line(v.co) and abs(v.co.x) < wide * 1.03}
    hair = keep_only(body, keep)
    middle = Vector((0, eye.y + 0.08, eye.z + 0.02))
    b = bmesh.new()
    b.from_mesh(hair.data)
    rim = {v for e in b.edges if e.is_boundary for v in e.verts}
    for v in rim:
        if abs(v.co.z - line(v.co)) < 0.015:
            v.co.z = line(v.co)
    for v in b.verts:
        tuft = 0.5 + 0.5 * math.sin(v.co.x * 140 + v.co.z * 60) * math.sin(v.co.y * 120 - v.co.z * 90)
        v.co += (v.co - middle).normalized() * (0.002 if v in rim else 0.013 + 0.010 * tuft + 0.008 * smooth(crown - 0.06, crown, v.co.z))
    b.to_mesh(hair.data)
    b.free()
    apply(hair, "DECIMATE", ratio=min(1, 600 / triangles(hair)))
    return hair


def make_brows(tree, eyes):
    verts, faces, weights = [], [], []
    for eye in eyes:
        side = math.copysign(1, eye.x)
        first = len(verts)
        for i in range(5):
            t = i / 4
            x, z = eye.x + side * (t - 0.45) * 0.046, eye.z + 0.021 + 0.005 * math.sin(math.pi * min(t * 1.3, 1)) - 0.004 * t
            for up in (-0.0035 * (1 - 0.5 * t), 0.0035 * (1 - 0.5 * t)):
                hit = tree.ray_cast(Vector((x, eye.y - 0.2, z + up)), Vector((0, 1, 0)))[0]
                verts.append(hit + Vector((0, -0.0025, 0)))
                weights.append({"head": 1})
        for i in range(4):
            q = [first + 2 * i, first + 2 * i + 2, first + 2 * i + 3, first + 2 * i + 1]
            faces.append(q if side > 0 else q[::-1])
    return new_mesh("brows", verts, faces, weights)


# ---- the model

default = make_body(0.1)
scale = 0.1 * HEIGHT / body_height(default)
bpy.data.objects.remove(default)
base = make_body(scale)
print("base mesh: body triangles", sum(len(p.vertices) - 2 for p in base.data.polygons if max(p.vertices) < 13380), "height", round(body_height(base), 3))
rig = HumanService.add_builtin_rig(base, "game_engine")
rig.name = rig.data.name = "Mpfb_Rig"

body = keep_only(base, members(base, "body"))
eyes = [keep_only(base, members(base, f"helper-{s}-eye")) for s in "lr"]
middles = [sum((v.co for v in e.data.vertices), Vector()) / len(e.data.vertices) for e in eyes]
tree = BVHTree.FromPolygons([v.co for v in body.data.vertices], [p.vertices for p in body.data.polygons])
hair = make_hair(body, middles[0], rig)
brows = make_brows(tree, middles)
arms = {g.index for g in body.vertex_groups if g.name.startswith(("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky"))}
arm = {v.index for v in body.data.vertices if sum(g.weight for g in v.groups if g.group in arms) > 0.3}
trunk = BVHTree.FromPolygons([v.co for v in body.data.vertices], [p.vertices for p in body.data.polygons if not arm.intersection(p.vertices)])
waist = rig.data.bones["spine_01"].head_local.z + 0.02
skirt = make_skirt(trunk, rig, waist - 0.40, waist, 7, 0.035, True, "loincloth")
belt = make_skirt(trunk, rig, waist - 0.035, waist + 0.005, 1, 0.0, False, "belt")
for v in belt.data.vertices:
    v.co.x *= 1.035
    v.co.y = 0.01 + (v.co.y - 0.01) * 1.035

# Keep more of the face and hands than of the rest, and the shoulders round.
fine = body.vertex_groups.new(name="fine")
hands = {g.index for g in body.vertex_groups if g.name[:-5] in ("thumb", "index", "middle", "ring", "pinky")}
face = middles[0].y + 0.06
round_ = {body.vertex_groups[f"{n}_{s}"].index for n in ("clavicle", "upperarm") for s in "lr"}
shoulder = rig.data.bones["upperarm_l"].head_local
for v in body.data.vertices:
    top = (Vector((abs(v.co.x), v.co.y, v.co.z)) - shoulder).length < 0.12 and any(g.group in round_ and g.weight > 0.3 for g in v.groups)
    near = v.co.y < face and abs(v.co.z - middles[0].z + 0.02) < 0.10 and abs(v.co.x) < 0.07
    fine.add([v.index], 0.1 if near or any(g.group in hands and g.weight > 0.3 for g in v.groups) else 0.4 if top else 1, "REPLACE")
whole = triangles(body)
apply(body, "DECIMATE", ratio=BODY_TRIANGLES / whole, vertex_group="fine", vertex_group_factor=0.6, use_symmetry=True, symmetry_axis="X")


def eye_colour(middle):
    front = min(v.co.y for v in eyes[0].data.vertices)
    def pick(p):
        dark = p.center.y < front + 0.006 and (Vector((p.center.x, p.center.z)) - Vector((middle.x, middle.z))).length < 0.0075
        return (*COLOURS[HAIR], HAIR / 8) if dark else (*EYE_WHITE, FIBRE / 8)
    return pick


paint(body, SKIN)
for e, m in zip(eyes, middles):
    paint(e, FIBRE, eye_colour(m))
    e.vertex_groups.clear()
    e.vertex_groups.new(name="head").add(range(len(e.data.vertices)), 1, "REPLACE")
paint(hair, HAIR)
paint(brows, HAIR)
paint(skirt, CLOTH)
paint(belt, FIBRE)
pieces = {"body": body, "eyes": eyes[0], "eye": eyes[1], "hair": hair, "brows": brows, "loincloth": skirt, "belt": belt}
print("triangles by piece", {k: triangles(o) for k, o in pieces.items()})
bpy.ops.object.select_all(action="DESELECT")
for o in pieces.values():
    o.parent = None
    o.select_set(True)
bpy.context.view_layer.objects.active = body
bpy.ops.object.join()
human = body
human.name = human.data.name = "HumanMPFB_LOD0"
human.modifiers.clear()
bones = {b.name for b in rig.data.bones}
for g in list(human.vertex_groups):
    if g.name not in bones:
        human.vertex_groups.remove(g)
bpy.ops.object.vertex_group_limit_total(group_select_mode="ALL", limit=4)
bpy.ops.object.vertex_group_normalize_all(group_select_mode="ALL", lock_active=False)
bpy.ops.object.shade_smooth()
human.data.materials.append(bpy.data.materials.new("HumanMPFB"))
human.parent = rig
bpy.data.objects.remove(base)

far = human.copy()
far.data = human.data.copy()
far.name = far.data.name = "HumanMPFB_LOD1"
bpy.context.scene.collection.objects.link(far)
apply(far, "DECIMATE", ratio=FAR)
for o in (human, far):
    o.modifiers.new("Armature", "ARMATURE").object = rig

# ---- the motion

ours = bpy.data.objects["Srishti_Rig"]
BONES = {"Root": "Root", "pelvis": "Pelvis", "spine_01": "Spine", "spine_02": "Spine.001", "spine_03": "Chest", "neck_01": "Neck", "head": "Head"}
for s in "lr":
    S = s.upper()
    BONES.update({f"clavicle_{s}": f"Shoulder.{S}", f"upperarm_{s}": f"UpperArm.{S}", f"lowerarm_{s}": f"Forearm.{S}", f"hand_{s}": f"Hand.{S}",
                  f"thigh_{s}": f"Thigh.{S}", f"calf_{s}": f"Shin.{S}", f"foot_{s}": f"Foot.{S}", f"ball_{s}": f"Toe.{S}"})
    for finger in ("thumb", "index", "middle", "ring", "pinky"):
        for n in "123":
            BONES[f"{finger}_0{n}_{s}"] = f"{finger.title()}.0{n}.{S}"
# The two rigs rest in other poses: which way a limb points at rest, from this joint to that one.
NEXT = {"upperarm": "lowerarm", "lowerarm": "hand", "thigh": "calf", "calf": "foot"}


def rest(armature, name):
    return armature.data.bones[name].matrix_local


def palm(armature, hand, index, middle, pinky):
    """Axes of a hand at rest: along it, across the knuckles, out of its back."""
    at = lambda n: rest(armature, n).translation
    along = (at(middle) - at(hand)).normalized()
    across = at(index) - at(pinky)
    across = (across - along * across.dot(along)).normalized()
    return Matrix((along, across, along.cross(across))).transposed()


ALIGN = {}
for bone, source in BONES.items():
    kind, s = bone[:-2], bone[-1]
    turn = Matrix.Identity(3)
    if kind in NEXT:
        child = f"{NEXT[kind]}_{s}"
        here = rest(rig, child).translation - rest(rig, bone).translation
        there = rest(ours, BONES[child]).translation - rest(ours, source).translation
        turn = here.rotation_difference(there).to_matrix()
    elif kind == "hand" or kind[:-3] in ("thumb", "index", "middle", "ring", "pinky"):
        S = s.upper()
        turn = palm(ours, f"Hand.{S}", f"Index.01.{S}", f"Middle.01.{S}", f"Pinky.01.{S}") @ \
            palm(rig, f"hand_{s}", f"index_01_{s}", f"middle_01_{s}", f"pinky_01_{s}").transposed()
    ALIGN[bone] = turn
for s in "lr":
    # The wrist's turn is shared with the lower arm, or the skin there would wring.
    half = ALIGN[f"lowerarm_{s}"].to_quaternion()
    axis = (rest(ours, f"Hand.{s.upper()}").translation - rest(ours, f"Forearm.{s.upper()}").translation).normalized()
    wring = ALIGN[f"hand_{s}"].to_quaternion() @ half.inverted()
    twist = 2 * math.atan2(Vector((wring.x, wring.y, wring.z)).dot(axis), wring.w)
    twist = (twist + math.pi) % (2 * math.pi) - math.pi
    print("wrist against lower arm", s, round(math.degrees(twist)), "degrees")
    ALIGN[f"lowerarm_{s}"] = Matrix.Rotation(twist / 2, 3, axis) @ ALIGN[f"lowerarm_{s}"]


def leg(armature, *names):
    p = [rest(armature, n).translation for n in names]
    return (p[1] - p[0]).length + (p[2] - p[1]).length


RATIO = leg(rig, "thigh_l", "calf_l", "foot_l") / leg(ours, "Thigh.L", "Shin.L", "Foot.L")
order = [b for b in rig.data.bones if not b.parent]
for b in order:
    order.extend(b.children)
scene = bpy.context.scene
scene.render.fps = 30
for t in ours.animation_data.nla_tracks:
    t.mute = True


def play(armature, action):
    armature.animation_data_create()
    armature.animation_data.action = action
    if action and action.slots:
        armature.animation_data.action_slot = action.slots[0]


def retarget(clip, action, first, last, lift):
    baked = bpy.data.actions.new(f"mpfb_{clip}")
    play(rig, None)
    rig.animation_data.action = baked
    before = {}
    for frame in range(first, last + 1):
        play(ours, action)
        scene.frame_set(frame)
        done = {}
        for b in order:
            fixed = (b.parent.matrix_local.inverted() @ b.matrix_local) if b.parent else b.matrix_local
            start = (done[b.parent.name] if b.parent else Matrix()) @ fixed
            p = rig.pose.bones[b.name]
            source = ours.pose.bones[BONES[b.name]]
            moved = source.matrix.to_3x3().normalized() @ rest(ours, source.name).to_3x3().transposed()
            want = (moved @ ALIGN[b.name] @ b.matrix_local.to_3x3()).to_4x4()
            want.translation = start.translation
            if b.name == "pelvis":
                want.translation = b.matrix_local.translation + (source.matrix.translation - rest(ours, source.name).translation) * RATIO + Vector((0, 0, lift))
            done[b.name] = want
            basis = start.inverted() @ want
            turn = basis.to_quaternion()
            if b.name in before:
                turn.make_compatible(before[b.name])
            before[b.name] = turn.copy()
            p.rotation_mode = "QUATERNION"
            p.rotation_quaternion = turn
            p.keyframe_insert("rotation_quaternion", frame=frame)
            if b.name == "pelvis":
                p.location = basis.translation
                p.keyframe_insert("location", frame=frame)
    return baked


def soles(armature, feet, mesh, frames, action):
    """Per frame: lowest point of the mesh, and where each ankle and ball is."""
    play(armature, action)
    low, at = [], []
    for f in frames:
        scene.frame_set(f)
        e = mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
        co = np.empty(len(e.data.vertices) * 3, np.float32)
        e.data.vertices.foreach_get("co", co)
        low.append(float(co.reshape(-1, 3)[:, 2].min()))
        at.append([armature.pose.bones[n].head[:] for n in feet])
    return np.array(low), np.array(at)


def slide(at):
    """How unevenly a foot on the ground goes back while walking on the spot: metres a second around its mean."""
    speeds, off = [], []
    for foot in range(2):
        ball = at[:, foot]
        pace = np.diff(ball[:, 1]) * scene.render.fps
        down = (ball[1:, 2] < ball[:, 2].min() + 0.015) & (pace > 0.2)
        speeds.append(pace[down].mean() if down.any() else 0)
        off.append(pace[down].std() if down.any() else 0)
    return round(float(np.mean(speeds)), 3), round(float(np.mean(off)), 3)


our_body = bpy.data.objects["Srishti_Body"]
made = {}
for clip in CLIPS:
    strip = next(t for t in ours.animation_data.nla_tracks if t.name == clip).strips[0]
    first, last = int(strip.action_frame_start), int(strip.action_frame_end)
    frames = range(first, last + 1)
    baked = retarget(clip, strip.action, first, last, 0)
    low_ours, at_ours = soles(ours, ("Toe.L", "Toe.R"), our_body, frames, strip.action)
    low, at = soles(rig, ("ball_l", "ball_r"), human, frames, baked)
    lift = float(np.median(low_ours - low))
    raw = low.copy()
    bpy.data.actions.remove(baked)
    baked = retarget(clip, strip.action, first, last, lift)
    low, at = soles(rig, ("ball_l", "ball_r"), human, frames, baked)
    made[clip] = (baked, first, last)
    print(f"CLIP {clip}: frames {first}-{last}, leg ratio {RATIO:.3f}, lift {lift * 1000:.1f} mm")
    print(f"  lowest point, mm: ours {low_ours.min() * 1000:.1f}..{low_ours.max() * 1000:.1f}, mpfb before lift {raw.min() * 1000:.1f}..{raw.max() * 1000:.1f}, after {low.min() * 1000:.1f}..{low.max() * 1000:.1f}")
    print(f"  foot on the ground, (m/s, uneven by): ours {slide(at_ours)}, mpfb {slide(at)}")
    # Hands in the body: a knuckle is inside where the skin around it shows its back on all sides. And
    # hands in the cloth, where it goes all the way round them.
    deep, cloth, when = 0, 0, set()
    middle = {g.index for g in human.vertex_groups if g.name.startswith(("pelvis", "spine", "thigh"))}
    owner = [max(v.groups, key=lambda g: g.weight).group if v.groups else -1 for v in human.data.vertices]
    part = [round(human.data.color_attributes["Col"].data[p.loop_start].color[3] * 8) for p in human.data.polygons]
    skin = [tuple(p.vertices) for p in human.data.polygons if part[p.index] == SKIN and all(owner[i] in middle for i in p.vertices)]
    skirts = [tuple(p.vertices) for p in human.data.polygons if part[p.index] == CLOTH]
    ways = [Vector(w) for w in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0))]
    play(rig, baked)
    for f in frames:
        scene.frame_set(f)
        e = human.evaluated_get(bpy.context.evaluated_depsgraph_get())
        co = [v.co for v in e.data.vertices]
        body_now, cloth_now = BVHTree.FromPolygons(co, skin), BVHTree.FromPolygons(co, skirts)
        for s in "lr":
            for n in ("hand", "index_01", "pinky_01", "index_03", "thumb_03"):
                p = rig.pose.bones[f"{n}_{s}"].tail
                hits = [body_now.ray_cast(p, w) for w in ways]
                if all(h[0] and h[1].dot(w) > 0 for h, w in zip(hits, ways)):
                    deep = max(deep, body_now.find_nearest(p)[3])
                if all(cloth_now.ray_cast(p, w)[0] for w in ways):
                    cloth = max(cloth, cloth_now.find_nearest(p)[3])
                    when.add(f)
    print(f"  knuckles: in the body by {deep * 1000:.0f} mm at worst, in the loincloth by {cloth * 1000:.0f} mm in {len(when)} of {len(frames)} frames")

for o in (human, far):
    print(o.name, "triangles", triangles(o), "vertices", len(o.data.vertices))
print("bones", len(rig.data.bones), "deform", sum(b.use_deform for b in rig.data.bones))

if PREVIEW:
    for o in bpy.data.objects:
        o.hide_render = o not in (human,)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.color_type = "VERTEX"
    scene.render.resolution_x, scene.render.resolution_y = 500, 800

    def shot(name, clip, frame, angle, size=1.95, z=0.9):
        play(rig, made[clip][0])
        scene.frame_set(frame)
        a = math.radians(angle)
        cam.location = (4 * math.sin(a), -4 * math.cos(a), z)
        cam.rotation_euler = (math.pi / 2, 0, a)
        cam.data.ortho_scale = size
        scene.render.filepath = os.path.join(PREVIEW, name + ".png")
        bpy.ops.render.render(write_still=True)

    shot("idle-front", "idle", 1, 0)
    shot("idle-side", "idle", 60, 55)
    shot("idle-face", "idle", 1, 25, 0.42, 1.6)
    for f in (1, 9, 17, 25):
        shot(f"walk-{f}", "walk", f, 70)

# ---- the file

play(ours, None)
rig.animation_data.action = None
for clip, (action, first, last) in made.items():
    track = rig.animation_data.nla_tracks.new()
    track.name = clip
    strip = track.strips.new(clip, first, action)
    strip.name = clip
bpy.ops.object.select_all(action="DESELECT")
for o in (rig, human, far):
    o.select_set(True)
bpy.context.view_layer.objects.active = rig
os.makedirs(OUT, exist_ok=True)
bpy.ops.export_scene.fbx(
    filepath=os.path.join(OUT, "HumanMPFB.fbx"), use_selection=True, object_types={"ARMATURE", "MESH"},
    apply_scale_options="FBX_SCALE_ALL", axis_forward="-Z", axis_up="Y", colors_type="LINEAR",
    use_armature_deform_only=True, add_leaf_bones=False, mesh_smooth_type="FACE", path_mode="STRIP",
    bake_anim=True, bake_anim_use_nla_strips=True, bake_anim_use_all_actions=False, bake_anim_simplify_factor=0.1,
)
print("written", os.path.getsize(os.path.join(OUT, "HumanMPFB.fbx")), "bytes")
