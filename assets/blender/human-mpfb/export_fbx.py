"""Move our own human's clips over to the MPFB man and woman, and export them for the Unity client.

    blender -b <humans.blend from build.py> --python export_fbx.py -- <srishti-human.blend> <out_dir> Male|Female [<preview_dir> [<clip>,<clip>...]]

The clips come from Srishti_Rig in the project owner's own Blender file, which is only read. The two rigs rest in
other poses and have other lengths, so each clip is
  1. turned over bone by bone, with the difference between the resting poses taken out,
  2. set on the ground by what touches it there: seat and back, or else the feet,
  3. given back its planted feet, hands that meet, and hands at the face,
  4. cleared of hands that go into the body, the clothes or the ground.
The work clips are made anew by actions.py, and cloth.py lets skirts fall in all of them. Besides its own bones the rig
gets hold_r, hold_l and hold_head, which go where the things are that people carry, and cloth_0 to cloth_7.
One FBX comes out for each sex: one skinned mesh for each set of clothes in outfits.json, near (LOD0) and far (LOD1).
"""
import json
import math
import os
import sys
import time

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import actions
import cloth

SOURCE, OUT, SEX, *REST = sys.argv[sys.argv.index("--") + 1:]
PREVIEW = REST[0] if REST else None
# Only these, and no file: to try out an action.
ONLY = REST[1].split(",") if len(REST) > 1 else None
HERE = os.path.dirname(os.path.abspath(__file__))
FAR_TRIANGLES = 1500
SKIN = 0
# The clips the client plays (HumanClips in Srishti.Core).
OLD = ["idle", "walk", "run", "walk_carry", "injured", "talk", "listen", "talk_expressive", "comfort", "sleeping",
       "mourn", "forage", "eat", "drink", "hunt_ready", "curious", "frightened", "tired", "think"]
CLIPS = [*OLD, *(c for c in actions.ACTIONS if c not in OLD)]
GAITS = ["walk", "run", "walk_carry", "injured"]

scene = bpy.context.scene
scene.render.fps = 30
rig = bpy.data.objects[f"{SEX}_Rig"]
with bpy.data.libraries.load(SOURCE, link=False) as (there, here):
    here.objects = ["Srishti_Rig", "Srishti_Body"]
ours, our_body = here.objects
for o in here.objects:
    scene.collection.objects.link(o)



def add_bones():
    """Bones for things and cloth. They rest along Y, so that they turn as the world does."""
    scene.collection.objects.link(rig) if rig.name not in scene.collection.all_objects else None
    bpy.context.view_layer.objects.active = rig
    waist = [v.co for v in SKIRT.data.vertices[:cloth.AROUND]]
    z, y = waist[0].z, sum(v.y for v in waist) / len(waist)
    bpy.ops.object.mode_set(mode="EDIT")
    bones = rig.data.edit_bones
    places = {"hold_r": ("hand_r", bones["middle_01_r"].head), "hold_l": ("hand_l", bones["middle_01_l"].head), "hold_head": ("head", bones["head"].tail)}
    for k, name in enumerate(cloth.NAMES):
        angle = 2 * math.pi * k / cloth.BONES
        places[name] = "pelvis", Vector((0.16 * math.sin(angle), y - 0.16 * math.cos(angle), z - 0.05))
    for name, (parent, at) in places.items():
        b = bones.new(name)
        b.head, b.tail, b.roll = at, at + Vector((0, 0.05, 0)), 0
        b.parent, b.use_deform = bones[parent], True
    bpy.ops.object.mode_set(mode="OBJECT")


def slim(body):
    """What the skirt hides stands back a little, so that it stays beneath."""
    top, hem = max(v.co.z for v in SKIRT.data.vertices[:cloth.AROUND]) - 0.02, rig.data.bones["thigh_l"].head_local.z - 0.2
    legs = {g.index for g in body.vertex_groups if g.name.startswith(("pelvis", "thigh", "spine_01", "spine_02"))}
    normals = [v.normal.copy() for v in body.data.vertices]
    for v, n in zip(body.data.vertices, normals):
        own = sum(g.weight for g in v.groups if g.group in legs)
        share = own * min(max((top - v.co.z) / 0.05, 0), 1) * min(max((v.co.z - hem) / 0.08, 0), 1)
        v.co -= n * 0.007 * share


def cloth_groups(obj):
    """The skirt's points go with the cloth bones instead of the legs."""
    count = len(obj.data.vertices) // 2
    rows = count // cloth.AROUND - 1
    assert (rows + 1) * cloth.AROUND == count, "the skirt is not the grid that build.py makes"
    shares = cloth.shares(rows)
    obj.vertex_groups.clear()
    for k, name in enumerate(["pelvis", *cloth.NAMES]):
        group = obj.vertex_groups.new(name=name)
        for i in range(2 * count):
            w = shares[i % count][k - 1] if k else 1 - shares[i % count].sum()
            if w > 0.002:
                group.add([i], float(w), "REPLACE")


SKIRT = bpy.data.objects.get(f"{SEX}_Loincloth") or bpy.data.objects.get(f"{SEX}_WrapSkirt")
add_bones()
slim(bpy.data.objects[f"{SEX}_Body"])
# As it was made, held by the bones of the skin beneath.
HANGING = SKIRT.copy()
HANGING.data = SKIRT.data.copy()
cloth_groups(SKIRT)

BONES = {"Root": "Root", "pelvis": "Pelvis", "spine_01": "Spine", "spine_02": "Spine.001", "spine_03": "Chest", "neck_01": "Neck", "head": "Head"}
FINGERS = ("thumb", "index", "middle", "ring", "pinky")
for s in "lr":
    S = s.upper()
    BONES.update({f"clavicle_{s}": f"Shoulder.{S}", f"upperarm_{s}": f"UpperArm.{S}", f"lowerarm_{s}": f"Forearm.{S}", f"hand_{s}": f"Hand.{S}",
                  f"thigh_{s}": f"Thigh.{S}", f"calf_{s}": f"Shin.{S}", f"foot_{s}": f"Foot.{S}", f"ball_{s}": f"Toe.{S}"})
    for finger in FINGERS:
        for n in "123":
            BONES[f"{finger}_0{n}_{s}"] = f"{finger.title()}.0{n}.{S}"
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


def alignments():
    """What turns each of our bones at rest to how the same one of Srishti_Rig rests."""
    align = {}
    for bone, source in BONES.items():
        kind, s = bone[:-2], bone[-1]
        turn = Matrix.Identity(3)
        if kind in NEXT:
            child = f"{NEXT[kind]}_{s}"
            turn = (rest(rig, child).translation - rest(rig, bone).translation).rotation_difference(rest(ours, BONES[child]).translation - rest(ours, source).translation).to_matrix()
        elif kind == "hand" or kind[:-3] in FINGERS:
            S = s.upper()
            turn = palm(ours, f"Hand.{S}", f"Index.01.{S}", f"Middle.01.{S}", f"Pinky.01.{S}") @ palm(rig, f"hand_{s}", f"index_01_{s}", f"middle_01_{s}", f"pinky_01_{s}").transposed()
        align[bone] = turn
    for s in "lr":
        # The wrist's turn is shared with the lower arm, or the skin there would wring.
        S = s.upper()
        axis = (rest(ours, f"Hand.{S}").translation - rest(ours, f"Forearm.{S}").translation).normalized()
        wring = align[f"hand_{s}"].to_quaternion() @ align[f"lowerarm_{s}"].to_quaternion().inverted()
        twist = 2 * math.atan2(Vector((wring.x, wring.y, wring.z)).dot(axis), wring.w)
        twist = (twist + math.pi) % (2 * math.pi) - math.pi
        align[f"lowerarm_{s}"] = Matrix.Rotation(twist / 2, 3, axis) @ align[f"lowerarm_{s}"]
    return align


# ---- Both bodies as plain numbers. A bone is how far it has turned from rest (3 x 3) and where its head is.

ORDER = [b for b in rig.data.bones if not b.parent]
for b in ORDER:
    ORDER.extend(b.children)
NAMES = [b.name for b in ORDER]
AT = {n: i for i, n in enumerate(NAMES)}
PARENT = [AT[b.parent.name] if b.parent else -1 for b in ORDER]
HEADS = np.array([b.head_local[:] for b in ORDER])
_align = alignments()
ALIGN = np.array([_align.get(n, Matrix.Identity(3)) for n in NAMES])
OUR_NAMES = [b.name for b in ours.data.bones]
OUR_AT = {n: i for i, n in enumerate(OUR_NAMES)}
OUR_REST = np.array([b.matrix_local for b in ours.data.bones])


def ease(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def calm(values, width):
    """Evens out over the frames of a loop; its last frame is its first."""
    if len(values) < 4:
        return values
    loop = values[:-1]
    k = np.arange(-3 * width, 3 * width + 1)
    w = np.exp(-0.5 * (k / width) ** 2)
    w /= w.sum()
    out = sum(wi * np.roll(loop, ki, axis=0) for ki, wi in zip(k, w))
    return np.concatenate([out, out[:1]])


def widest(values, width):
    """The largest push around each frame, so that evening out does not let a hand back in."""
    loop = values[:-1]
    sizes = np.linalg.norm(loop, axis=-1)
    out, best = loop.copy(), sizes.copy()
    for k in range(-width, width + 1):
        other, size = np.roll(loop, k, axis=0), np.roll(sizes, k)
        more = size > best
        out[more], best[more] = other[more], size[more]
    return np.concatenate([out, out[:1]])


class Skin:
    def __init__(self, objects, names, heads):
        points, normals, index, weight, part, cloth = [], [], [], [], [], []
        for o in objects:
            bone = {g.index: names.index(g.name) for g in o.vertex_groups if g.name in names}
            for v in o.data.vertices:
                held = sorted(((g.weight, bone[g.group]) for g in v.groups if g.group in bone), reverse=True)[:4]
                total = sum(w for w, _ in held)
                held += [(0, 0)] * (4 - len(held))
                points.append(v.co[:])
                normals.append(v.normal[:])
                index.append([i for _, i in held])
                weight.append([w / total for w, _ in held])
                part.append(o.name.split("_")[-1])
        self.points, self.normals, self.index, self.weight = np.array(points), np.array(normals), np.array(index), np.array(weight)
        self.part, self.heads = np.array(part), heads
        self.main = np.array([names[i] for i in self.index[:, 0]])

    def some(self, pick):
        one = object.__new__(Skin)
        one.points, one.normals, one.index, one.weight, one.part, one.main, one.heads = self.points[pick], self.normals[pick], self.index[pick], self.weight[pick], self.part[pick], self.main[pick], self.heads
        return one

    def posed(self, turns, heads, normals=False):
        out = np.zeros((len(turns), len(self.points), 3))
        facing = np.zeros_like(out) if normals else None
        for k in range(4):
            i = self.index[:, k]
            g, w = turns[:, i], self.weight[None, :, k, None]
            out += w * (np.einsum("fvij,vj->fvi", g, self.points - self.heads[i]) + heads[:, i])
            if normals:
                facing += w * np.einsum("fvij,vj->fvi", g, self.normals)
        if normals:
            facing /= np.linalg.norm(facing, axis=-1, keepdims=True) + 1e-9
            return out, facing
        return out


LOOSE = {}


class Surface:
    """Points spread over the faces between some points of a skin; its own lie far apart on the legs."""
    def __init__(self, skin, faces, apart):
        self.skin, spots = skin, []
        for f in faces:
            a, b, c = (skin.points[i] for i in f)
            n = max(1, int(np.ceil(max(np.linalg.norm(a - b), np.linalg.norm(b - c), np.linalg.norm(c - a)) / apart)))
            spots += [(*f, (i + 1 / 3) / n, (j + 1 / 3) / n) for i in range(n) for j in range(n - i)]
        spots = np.array(spots)
        self.faces, u, v = spots[:, :3].astype(int), spots[:, 3], spots[:, 4]
        self.shares = np.stack([1 - u - v, u, v], -1)
        self.points = self.mix(skin.points[None])[0]

    def mix(self, values):
        return np.einsum("fski,sk->fsi", values[:, self.faces], self.shares)

    def posed(self, turns, heads, normals=True):
        points, facing = self.skin.posed(turns, heads, True)
        facing = self.mix(facing)
        return self.mix(points), facing / (np.linalg.norm(facing, axis=-1, keepdims=True) + 1e-9)


def chain(turns, start):
    """Where every bone's head is, when the pelvis is there. Those in LOOSE go their own way."""
    heads = np.zeros((len(turns), len(NAMES), 3))
    for i, p in enumerate(PARENT):
        if NAMES[i] == "pelvis":
            heads[:, i] = start
        elif p >= 0:
            heads[:, i] = heads[:, p] + np.einsum("fij,j->fi", turns[:, p], HEADS[i] - HEADS[p])
        else:
            heads[:, i] = HEADS[i]
        if i in LOOSE and len(LOOSE[i]) == len(turns):
            heads[:, i] = LOOSE[i]
    return heads


def swing(a, b):
    """The shortest turn from directions a to b, for every frame."""
    a, b = a / np.linalg.norm(a, axis=-1, keepdims=True), b / np.linalg.norm(b, axis=-1, keepdims=True)
    v, c = np.cross(a, b), np.sum(a * b, -1)
    k = np.zeros((len(a), 3, 3))
    k[:, 0, 1], k[:, 0, 2], k[:, 1, 0], k[:, 1, 2], k[:, 2, 0], k[:, 2, 1] = -v[:, 2], v[:, 1], v[:, 2], -v[:, 0], -v[:, 1], v[:, 0]
    return np.eye(3) + k + np.einsum("fij,fjk->fik", k, k) / (1 + c)[:, None, None]


def reach(turns, heads, start, upper, lower, end, to):
    """Bends a limb in the plane it is bent in, so that its end comes to a place; the end keeps its own turn."""
    u, l, e = AT[upper], AT[lower], AT[end]
    h, k, a = heads[:, u], heads[:, l], heads[:, e]
    up, low = np.linalg.norm(HEADS[l] - HEADS[u]), np.linalg.norm(HEADS[e] - HEADS[l])
    way = to - h
    far = np.linalg.norm(way, axis=-1, keepdims=True)
    way = way / far
    far = np.clip(far, abs(up - low) + 0.01, (up + low) * 0.999)
    pole = k - h
    pole = pole - way * np.sum(pole * way, -1, keepdims=True)
    size = np.linalg.norm(pole, axis=-1, keepdims=True)
    pole = pole / np.maximum(size, 1e-6)
    along = (up * up + far * far - low * low) / (2 * far)
    knee = h + way * along + pole * np.sqrt(np.maximum(up * up - along * along, 0))
    end_at = h + way * far
    turns[:, u] = np.einsum("fij,fjk->fik", swing(k - h, knee - h), turns[:, u])
    turns[:, l] = np.einsum("fij,fjk->fik", swing(a - k, end_at - knee), turns[:, l])
    return chain(turns, start)


def play(armature, action):
    armature.animation_data_create()
    armature.animation_data.action = action
    if action and action.slots:
        armature.animation_data.action_slot = action.slots[0]


def our_pose(clip):
    strip = next(t for t in ours.animation_data.nla_tracks if t.name == clip).strips[0]
    play(ours, strip.action)
    turns, heads = [], []
    for frame in range(int(strip.action_frame_start), int(strip.action_frame_end) + 1):
        scene.frame_set(frame)
        pose = np.array([b.matrix for b in ours.pose.bones])
        turns.append(np.einsum("bij,bkj->bik", pose[:, :3, :3], OUR_REST[:, :3, :3]))
        heads.append(pose[:, :3, 3])
    return np.array(turns), np.array(heads)


def front(tree, height):
    return np.array(tree.ray_cast(Vector((0, -1, height)), Vector((0, 1, 0)))[0])


def mouths():
    """The mouth of both, at rest."""
    def tree(o):
        return BVHTree.FromPolygons([v.co for v in o.data.vertices], [p.vertices for p in o.data.polygons])
    mine = bpy.data.objects[f"{SEX}_Body"]
    eye = np.mean([v.co[:] for v in bpy.data.objects[f"{SEX}_Eyes"].data.vertices], axis=0)
    return front(tree(our_body), rest(ours, "Eyes").translation.z - 0.065), front(tree(mine), eye[2] - 0.068)


LIMBS = ("upperarm", "lowerarm", "hand", *FINGERS)
with open(os.path.join(HERE, "outfits.json")) as f:
    SETS = {name: sexes[SEX] for name, sexes in json.load(f).items()}
PIECES = {o.name.split("_", 1)[1]: o for o in bpy.data.objects if o.parent == rig and o != HANGING}
WORN = sorted({p for looks in SETS.values() for look in looks for p in look})

mine = Skin([PIECES["Body"]], NAMES, HEADS)
theirs = Skin([our_body], OUR_NAMES, OUR_REST[:, :3, 3])
trunk_names, their_trunk = ("pelvis", "spine", "thigh"), ("Pelvis", "Spine", "Chest", "Thigh")
starts = lambda skin, names: np.array([n.startswith(names) for n in skin.main])
MY_SEAT, THEIR_SEAT = mine.some(starts(mine, ("pelvis", "spine"))), theirs.some(starts(theirs, ("Pelvis", "Spine", "Chest")))
MY_FEET = [mine.some(np.isin(mine.main, [f"foot_{s}", f"ball_{s}"])) for s in "lr"]
THEIR_FEET = [theirs.some(np.isin(theirs.main, [f"Foot.{S}", f"Toe.{S}"])) for S in "LR"]
hard = ~starts(mine, LIMBS)
BODY = mine.some(hard)
clothes = Skin([PIECES[p] for p in WORN if p != "ShoulderWrap"], NAMES, HEADS)
middle = np.array([0, HEADS[AT["pelvis"]][1], 0])
outward = (clothes.points - middle) * (1, 1, 0)
CLOTH = clothes.some(np.sum(outward * clothes.normals, -1) > 0.3 * np.linalg.norm(outward, axis=-1))
# All of the clothes, and the faces of the skin that they may cover.
FULL, FULL_FACES = clothes, []
for o in [PIECES[p] for p in WORN if p != "ShoulderWrap"]:
    first = sum(len(PIECES[p].data.vertices) for p in WORN[:WORN.index(o.name.split("_", 1)[1])] if p != "ShoulderWrap")
    FULL_FACES += [[first + i for i in p.vertices] for p in o.data.polygons]
UNDER = np.flatnonzero(starts(mine, ("thigh", "pelvis", "spine")))
PIECES["Body"].data.calc_loop_triangles()
UNDER_FACES = np.array([t.vertices[:] for t in PIECES["Body"].data.loop_triangles if set(t.vertices) <= set(UNDER.tolist())])
# Bare skin below the belt; the plain cloth beneath may show.
_colours = PIECES["Body"].data.color_attributes["Col"].data
_waist = min(v.co.z for v in PIECES["Belt"].data.vertices)
UNDER_FACES = np.array([t.vertices[:] for t in PIECES["Body"].data.loop_triangles if set(t.vertices) <= set(UNDER.tolist())
                        and round(_colours[t.loops[0]].color[3] * 8) == SKIN and all(PIECES["Body"].data.vertices[i].co.z < _waist for i in t.vertices)])
HANDS = []
for s in "lr":
    hand = mine.some(np.array([n.endswith(f"_{s}") and n.startswith(("hand", *FINGERS)) for n in mine.main]))
    HANDS.append(hand.some(np.arange(0, len(hand.points), max(1, len(hand.points) // 90))))
OUR_MOUTH, MY_MOUTH = mouths()


def leg(heads, *names):
    p = [heads[n] for n in names]
    return np.linalg.norm(p[1] - p[0]) + np.linalg.norm(p[2] - p[1])


RATIO = leg({n: HEADS[i] for n, i in AT.items()}, "thigh_l", "calf_l", "foot_l") / leg({n: OUR_REST[i][:3, 3] for n, i in OUR_AT.items()}, "Thigh.L", "Shin.L", "Foot.L")


def lowest(skin, turns, heads):
    return skin.posed(turns, heads)[..., 2].min(1)


def sunk(hand, body, reach_in):
    """For every frame the push that brings the deepest point of a hand out of a body, and how deep it was."""
    (p, _), (b, n) = hand, body
    push, deep = np.zeros((len(p), 3)), np.zeros(len(p))
    for f in range(len(p)):
        low, high = p[f].min(0) - reach_in, p[f].max(0) + reach_in
        near = np.all((b[f] > low) & (b[f] < high), axis=1)
        if not near.any():
            continue
        bf, nf = b[f][near], n[f][near]
        away = p[f][:, None] - bf[None]
        size = np.einsum("pbi,pbi->pb", away, away)
        best = size.argmin(1)
        rows = np.arange(len(best))
        under = np.einsum("pi,pi->p", away[rows, best], nf[best])
        under[size[rows, best] > reach_in ** 2] = 0
        worst = under.argmin()
        if under[worst] < 0:
            push[f], deep[f] = -under[worst] * nf[best[worst]], -under[worst]
    return push, deep


def clear(turns, heads, start, rounds):
    """Takes the hands out of body, clothes and ground; returns how deep they are still in."""
    for turn in range(rounds + 1):
        body, cloth = BODY.posed(turns, heads, True), CLOTH.posed(turns, heads, True)
        depths = []
        for s, skin in zip("lr", HANDS):
            hand = skin.posed(turns, heads), None
            into_body, body_deep = sunk(hand, body, 0.05)
            into_cloth, cloth_deep = sunk(hand, cloth, 0.035)
            ground = np.maximum(0, 0.002 - hand[0][..., 2].min(1))
            depths.append((body_deep, cloth_deep, ground))
            if turn == rounds:
                continue
            push = np.where((body_deep > cloth_deep)[:, None], into_body, into_cloth)
            push = push * (1 + 0.004 / np.maximum(np.linalg.norm(push, axis=-1, keepdims=True), 0.004))
            push[:, 2] += ground
            push = calm(widest(push, 2), 2)
            heads = reach(turns, heads, start, f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}", heads[:, AT[f"hand_{s}"]] + push)
    return heads, np.array(depths)


def move_over(clip):
    their_turns, their_heads = our_pose(clip)
    frames = len(their_turns)
    LOOSE.clear()
    source = [BONES.get(n) or BONES[rig.data.bones[n].parent.name] for n in NAMES]
    turns = np.array([np.einsum("fij,jk->fik", their_turns[:, OUR_AT[o]], ALIGN[i]) for i, o in enumerate(source)]).transpose(1, 0, 2, 3)
    pelvis, their_pelvis = HEADS[AT["pelvis"]], OUR_REST[OUR_AT["Pelvis"]][:3, 3]
    start = pelvis + (their_heads[:, OUR_AT["Pelvis"]] - their_pelvis) * RATIO
    heads = chain(turns, start)

    # On the ground by seat or back where those lie on it, or else by whatever is lowest.
    seat = lowest(THEIR_SEAT, their_turns, their_heads)
    whole = lowest(theirs, their_turns, their_heads)
    rests = ease(0.05, 0.02, seat)
    # Only those who run leave the ground; our own clips hold some that kneel or lie a little above it.
    if clip not in GAITS:
        seat, whole = np.minimum(seat, 0), np.minimum(whole, 0)
    by_seat = np.maximum(seat, 0) - lowest(MY_SEAT, turns, heads)
    by_all = np.maximum(whole, 0) - lowest(mine, turns, heads)
    raw = lowest(mine, turns, heads)
    start[:, 2] += calm(by_seat * rests + by_all * (1 - rests), 1)
    heads = chain(turns, start)

    # Feet where they were, and on the ground when they were.
    for s, mine_foot, their_foot in zip("lr", MY_FEET, THEIR_FEET):
        S, ankle = s.upper(), heads[:, AT[f"foot_{s}"]].copy()
        there = their_heads[:, OUR_AT[f"Foot.{S}"]] * RATIO
        to = there + np.median(ankle - there, axis=0)
        to[:, 2] = ankle[:, 2]
        for _ in range(2):
            low = lowest(their_foot, their_turns, their_heads)
            off = np.maximum(low, 0) - lowest(mine_foot, turns, heads)
            # One that hangs free only has to stay above the ground.
            to[:, 2] += calm(np.where(low < 0.05, off * ease(0.05, 0.02, low), 0) + np.maximum(0, off - low) * ease(0.02, 0.05, low), 1)
            heads = reach(turns, heads, start, f"thigh_{s}", f"calf_{s}", f"foot_{s}", to)

    # Hands that meet, then hands at the face.
    grips = [heads[:, AT[f"middle_01_{s}"]] for s in "lr"]
    their_grips = [their_heads[:, OUR_AT[f"Middle.01.{S}"]] for S in "LR"]
    apart = their_grips[0] - their_grips[1]
    meet = ease(0.32, 0.16, np.linalg.norm(apart, axis=-1))[:, None]
    fix = (apart - (grips[0] - grips[1])) / 2 * meet
    face = [np.zeros((frames, 1))] * 2
    to_face = [np.zeros((frames, 3))] * 2
    for i in range(2):
        mouth = their_heads[:, OUR_AT["Head"]] + np.einsum("fij,j->fi", their_turns[:, OUR_AT["Head"]], OUR_MOUTH - OUR_REST[OUR_AT["Head"]][:3, 3])
        my_mouth = heads[:, AT["head"]] + np.einsum("fij,j->fi", turns[:, AT["head"]], MY_MOUTH - HEADS[AT["head"]])
        off = their_grips[i] - mouth
        face[i] = ease(0.26, 0.14, np.linalg.norm(off, axis=-1))[:, None]
        to_face[i] = my_mouth + off - grips[i]
    for i, s in enumerate("lr"):
        move = calm(to_face[i] * face[i] + (fix if i == 0 else -fix) * (1 - np.maximum(face[0], face[1])), 1)
        heads = reach(turns, heads, start, f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}", heads[:, AT[f"hand_{s}"]] + move)

    if clip in actions.ACTIONS:
        # Its arms are laid anew, and it is dressed after that.
        return turns, start
    heads = fall(turns, start)
    before = clear(turns.copy(), heads, start, 0)[1]
    heads, after = clear(turns, heads, start, 6)
    report(clip, raw, before, after, turns, heads, their_turns, their_heads)
    return turns, start


def fall(turns, start):
    """Lets the skirt fall for these poses."""
    for n in cloth.NAMES:
        LOOSE.pop(AT[n], None)
    heads = chain(turns, start)
    grid, rigid = CLOTHES.drape(turns, heads, AT["pelvis"], HEADS)
    grid = calm(grid, 1)
    R, P, centres = CLOTHES.fit(grid, rigid, turns[:, AT["pelvis"]])
    for k, n in enumerate(cloth.NAMES):
        turns[:, AT[n]] = R[:, k]
        LOOSE[AT[n]] = P[:, k] + np.einsum("fij,j->fi", R[:, k], HEADS[AT[n]] - centres[k])
    return chain(turns, start)


def between(a, b, share):
    """Part of the way from some turns to others."""
    step = np.swapaxes(a, -1, -2) @ b
    cos = np.clip((np.trace(step, axis1=-2, axis2=-1) - 1) / 2, -1, 1)
    angle = np.arccos(cos)
    axis = np.stack([step[..., 2, 1] - step[..., 1, 2], step[..., 0, 2] - step[..., 2, 0], step[..., 1, 0] - step[..., 0, 1]], -1)
    axis = axis / np.maximum(np.linalg.norm(axis, axis=-1, keepdims=True), 1e-9)
    k = np.zeros(step.shape)
    k[..., 0, 1], k[..., 0, 2], k[..., 1, 0], k[..., 1, 2], k[..., 2, 0], k[..., 2, 1] = -axis[..., 2], axis[..., 1], axis[..., 2], -axis[..., 0], -axis[..., 1], axis[..., 0]
    t = (angle * share)[..., None, None]
    return a @ (np.eye(3) + np.sin(t) * k + (1 - np.cos(t)) * (k @ k))


class Body:
    """What actions.py has to know of this one."""
    HEADS, AT, NAMES = HEADS, AT, NAMES
    chain, between = staticmethod(chain), staticmethod(between)
    PALMS, ELBOW, BELLY = {}, {}, 0


def know_body():
    unit = actions.unit
    for s in "lr":
        at = lambda n: HEADS[AT[f"{n}_{s}"]]
        along = unit(at("middle_01") - at("hand"))
        across = at("index_01") - at("pinky_01")
        across = unit(across - along * across.dot(along))
        palm = np.cross(along, across)
        bend = unit(at("middle_03") - at("middle_02")) - unit(at("middle_02") - at("middle_01"))
        side = 1 if palm.dot(bend) > 0 else -1
        Body.PALMS[s] = np.stack([along, across, palm * side], -1), side, (at("index_01") + at("middle_01") + at("pinky_01")) / 3 - along * 0.012
        Body.ELBOW[s] = np.cross(at("lowerarm") - at("upperarm"), at("hand") - at("lowerarm"))
    hair = np.array([v.co[:] for v in PIECES["Hair"].data.vertices])
    top = hair[hair[:, 2] > hair[:, 2].max() - 0.02]
    Body.CROWN = np.array([0, top[:, 1].mean(), hair[:, 2].max() - 0.008])
    tree = BVHTree.FromPolygons([v.co for v in PIECES["Body"].data.vertices], [p.vertices for p in PIECES["Body"].data.polygons])
    Body.SHOULDER = np.array(tree.ray_cast(Vector((-0.125, HEADS[AT["upperarm_r"]][1], 1.7)), Vector((0, 0, -1)))[0])


def act(clip, base):
    """An action of actions.py, on the ground and dressed."""
    LOOSE.clear()
    if clip == "sleeping":
        turns, start = base
        trunk = MY_SEAT.posed(turns[:1], chain(turns, start)[:1])[0]
        middle = chain(turns, start)[0, AT["spine_02"]]
        Body.BELLY = trunk[np.linalg.norm((trunk - middle)[:, :2], axis=-1) < 0.11][:, 2].max()
    pose = actions.ACTIONS[clip](Body, base) if clip in actions.BASES else actions.ACTIONS[clip](Body)
    turns, start = pose.turns, pose.start
    raw = lowest(mine, turns, chain(turns, start))
    heads = fall(turns, start)
    before = after = clear(turns.copy(), heads, start, 0)[1]
    if not pose.holds:
        # Empty hands may give way, those at work are where the work is.
        eased = turns.copy()
        there, depths = clear(eased, heads, start, 6)
        if max(d.max() for d in depths) < max(d.max() for d in before):
            turns, heads, after = eased, there, depths
    report(clip, raw, before, after, turns, heads, None, None)
    print("HANDS", SEX, clip, "out of reach by mm", {k: round(v * 1000) for k, v in pose.missed.items() if v > 0.001}, "wrist bent, turned, elbow aside", getattr(pose, "wrists", {}), "deepest at", [round(float(d[0].argmax() / len(turns)), 2) for d in after])
    return pose


def finish(pose):
    """Puts the bones for things where the things are, or else in the palms."""
    heads = chain(pose.turns, pose.start)
    sizes = {}
    for socket in actions.SOCKETS:
        if socket in pose.holds:
            at, turn, size = pose.holds[socket]
        elif socket == "hold_head":
            at, turn, size = heads[:, AT["head"]] + np.einsum("fij,j->fi", pose.turn("head"), Body.CROWN - HEADS[AT["head"]]), pose.turn("head"), None
        else:
            (at, turn), size = pose.in_palm(socket[-1]), None
        pose.turns[:, AT[socket]], LOOSE[AT[socket]] = turn, np.array(at)
        if size is not None and size.min() < 1:
            sizes[AT[socket]] = size
    return pose.turns, chain(pose.turns, pose.start), sizes


def slide(feet, height):
    """Mean speed of planted feet, and how unevenly they go, in m/s."""
    speeds, uneven = [], []
    for ball in feet:
        pace = np.linalg.norm(np.diff(ball[:, :2], axis=0), axis=-1) * 30
        back = np.diff(ball[:, 1]) * 30
        down = (ball[1:, 2] < ball[:, 2].min() + height) & (back > 0.1)
        if down.sum() > 2:
            speeds.append(back[down].mean())
            uneven.append(back[down].std())
        else:
            speeds.append(0)
            uneven.append(pace[ball[1:, 2] < 0.04].max() if (ball[1:, 2] < 0.04).any() else 0)
    return round(float(np.mean(speeds)), 3), round(float(np.mean(uneven)), 3)


RESULTS = {}


def inside_out(turns, heads):
    """The share of the skirt whose outer side is beneath its inner one, in percent."""
    sheets = WHOLE.posed(turns, heads)
    inner, outer = (x.reshape(len(turns), -1, cloth.AROUND, 3) for x in np.split(sheets, 2, 1))
    face = np.cross(np.gradient(inner, axis=1), np.roll(inner, -1, 2) - np.roll(inner, 1, 2))
    over = np.sum((outer - inner) * face, -1)
    return round(float(100 * (over * np.sign(np.median(over)) < 0).mean((1, 2)).max()), 1)


WHOLE = Skin([SKIRT], NAMES, HEADS)


def report(clip, raw, before, after, turns, heads, their_turns, their_heads):
    body, (cloth, out) = mine.posed(turns, heads), CLOTH.posed(turns, heads, True)
    # Skin that shows: cloth right behind it and none before it.
    spots = body[:, UNDER_FACES].mean(2)
    normals = np.cross(body[:, UNDER_FACES[:, 1]] - body[:, UNDER_FACES[:, 0]], body[:, UNDER_FACES[:, 2]] - body[:, UNDER_FACES[:, 0]])
    normals /= np.linalg.norm(normals, axis=-1, keepdims=True) + 1e-9
    dressed = FULL.posed(turns, heads)
    poke = []
    for f in range(0, len(turns), max(1, len(turns) // 6)):
        tree = BVHTree.FromPolygons(dressed[f].tolist(), FULL_FACES)
        shown = 0
        for spot, normal in zip(spots[f], normals[f]):
            # What lies on the ground nobody sees.
            if spot[2] < 0.03 and normal[2] < -0.3:
                continue
            spot, normal = Vector(spot), Vector(normal)
            inner, outer = tree.ray_cast(spot, -normal, 0.03), tree.ray_cast(spot, normal, 0.08)
            shown += inner[0] is not None and outer[0] is None and inner[3] > 0.002
        poke.append(shown / len(normals[f]))
    deep = lambda d: [int(round(d[:, k].max() * 1000)) for k in range(3)]
    low = body[..., 2].min(1)
    RESULTS[clip] = dict(frames=len(turns), low_before=round(float(raw.min()) * 1000, 1), low=[round(float(x) * 1000, 1) for x in (low.min(), low.max())],
                         hands_before=deep(before), hands=deep(after), skin_through_cloth=round(float(100 * max(poke)), 1), cloth_inside_out=inside_out(turns, heads))
    if their_turns is None and clip in ("carry_wood", "carry_head"):
        RESULTS[clip]["pace"] = [slide([heads[:, AT[f"ball_{s}"]] for s in "lr"], 0.015)]
    elif clip in GAITS:
        feet = [heads[:, AT[f"ball_{s}"]] for s in "lr"]
        their_feet = [their_heads[:, OUR_AT[f"Toe.{S}"]] for S in "LR"]
        RESULTS[clip]["pace"] = [slide(their_feet, 0.015), slide(feet, 0.015)]
    print("CLIP", SEX, clip, RESULTS[clip], round(time.process_time()), "s", flush=True)


def bake(clip, turns, heads, sizes):
    """Writes the pose as the turns of each bone against its parent."""
    action = bpy.data.actions.new(f"{SEX}_{clip}")
    play(rig, action)
    frames = np.arange(1, len(turns) + 1, dtype=np.float32)
    rests = np.array([np.array(b.matrix_local)[:3, :3] for b in ORDER])

    def curve(path, index, values):
        c = action.fcurve_ensure_for_datablock(rig, path, index=index)
        c.keyframe_points.add(len(frames))
        c.keyframe_points.foreach_set("co", np.stack([frames, values.astype(np.float32)], 1).ravel())
        c.update()

    for i, b in enumerate(ORDER):
        world = turns[:, i] @ rests[i]
        p = PARENT[i]
        base = (turns[:, p] @ rests[p]) @ (rests[p].T @ rests[i]) if p >= 0 else np.broadcast_to(rests[i], world.shape)
        own = np.einsum("fji,fjk->fik", base, world)
        q, last = [], None
        for m in own:
            one = Matrix(m).to_quaternion()
            if last:
                one.make_compatible(last)
            q.append(one[:])
            last = one
        q = np.array(q)
        rig.pose.bones[b.name].rotation_mode = "QUATERNION"
        for k in range(4):
            curve(f'pose.bones["{b.name}"].rotation_quaternion', k, q[:, k])
        if b.name == "pelvis" or i in LOOSE:
            due = heads[:, p] + np.einsum("fij,j->fi", turns[:, p], HEADS[i] - HEADS[p])
            off = np.einsum("fji,fj->fi", base, heads[:, i] - due)
            for k in range(3):
                curve(f'pose.bones["{b.name}"].location', k, off[:, k])
        if i in sizes:
            for k in range(3):
                curve(f'pose.bones["{b.name}"].scale', k, sizes[i])
    return action


def join(pieces, name):
    """One mesh of body and clothes, near and far."""
    copies = []
    for p in ["Body", "Eyes", "Brows", "Hair", *pieces]:
        c = PIECES[p].copy()
        c.data = PIECES[p].data.copy()
        scene.collection.objects.link(c)
        copies.append(c)
    with bpy.context.temp_override(active_object=copies[0], object=copies[0], selected_editable_objects=copies, selected_objects=copies):
        bpy.ops.object.join()
    near = copies[0]
    near.name = near.data.name = f"{name}_LOD0"
    near.data.materials.clear()
    near.data.materials.append(bpy.data.materials.get("Human") or bpy.data.materials.new("Human"))
    far = near.copy()
    far.data = near.data.copy()
    far.name = far.data.name = f"{name}_LOD1"
    scene.collection.objects.link(far)
    m = far.modifiers.new("thin", "DECIMATE")
    m.ratio = FAR_TRIANGLES / sum(len(p.vertices) - 2 for p in far.data.polygons)
    with bpy.context.temp_override(active_object=far, object=far, selected_objects=[far]):
        bpy.ops.object.modifier_move_to_index(modifier=m.name, index=0)
        bpy.ops.object.modifier_apply(modifier=m.name)
    for o in (near, far):
        print("MESH", o.name, sum(len(p.vertices) - 2 for p in o.data.polygons), "triangles", len(o.data.vertices), "vertices")
    return [near, far]


play(ours, None)
for t in ours.animation_data.nla_tracks:
    t.mute = True
our_body.hide_viewport = True
know_body()
# The grid is the first half of the skirt's points, its outside the second.
_points = np.array([v.co[:] for v in SKIRT.data.vertices])
_hips = set(np.flatnonzero(starts(mine, ("pelvis", "spine_01", "spine_02", "thigh", "calf"))).tolist())
_legs = Surface(mine, [t.vertices[:] for t in PIECES["Body"].data.loop_triangles if set(t.vertices) <= _hips], 0.028)
CLOTHES = cloth.Cloth(_points[:len(_points) // 2], _points[len(_points) // 2:], _legs, Skin([HANGING], NAMES, HEADS).some(np.arange(len(_points) // 2)), AT, HEADS)
made, moved, things = {}, {}, {}
for clip in CLIPS:
    if ONLY and clip not in ONLY and clip not in [actions.BASES.get(c) for c in ONLY]:
        continue
    if clip in OLD:
        moved[clip] = move_over(clip)
    if clip in actions.ACTIONS:
        pose = act(clip, moved.get(actions.BASES.get(clip)))
    else:
        pose = actions.Pose.after(Body, *moved[clip])
        if clip == "walk_carry":
            # What is held before the body, on both lower arms.
            chest = pose.turn("spine_03")
            yaw = np.degrees(np.arctan2(chest[:, 1, 0], chest[:, 0, 0]))
            pose.hold("hold_r", (pose.at("hand_l") + pose.at("hand_r")) / 2 + (0, 0.03, 0.03), actions.about((0, 0, 1), yaw))
    turns, heads, sizes = finish(pose)
    made[clip] = bake(clip, turns, heads, sizes), len(turns)
    things[clip] = {n: (heads[:, AT[n]], turns[:, AT[n]], sizes.get(AT[n])) for n in actions.SOCKETS}
meshes = {f"{era}_{i}": join(look, f"{era}_{i}") for era, looks in SETS.items() for i, look in enumerate(looks)}
with open(os.path.join(OUT, f"{SEX}.json"), "w") as f:
    json.dump({"ratio": RATIO, "clips": RESULTS}, f, indent=1)

if PREVIEW:
    import props
    for o in bpy.data.objects:
        o.hide_render = True
    shown = list(meshes.values())[-1][0]
    shown.hide_render = False
    shown_things = {t.name: t.finish() for t in (props.logs(), props.stone(), props.pot(), props.bundle(), props.hammerstone(), props.core(), props.flake(), props.axe("StoneAxe", props.STONE, 0.12),
                                                 props.digging_stick(), props.pole(), props.handful("Berries", "berries"), props.cord())}
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.color_type = "VERTEX"
    scene.render.resolution_x, scene.render.resolution_y = 400, 440
    cam.data.ortho_scale = 2.3
    floor = bpy.data.objects.new("floor", bpy.data.meshes.new("floor"))
    floor.data.from_pydata([(-3, -3, 0), (3, -3, 0), (3, 3, 0), (-3, 3, 0)], [], [(0, 1, 2, 3)])
    scene.collection.objects.link(floor)
    for clip, (action, frames) in made.items():
        if ONLY and clip not in ONLY:
            continue
        play(rig, action)
        for k, (share, angle) in enumerate(((0.02, 50), (0.22, 50), (0.45, 50), (0.63, 50), (0.75, 50), (0.22, -40), (0.45, -40), (0.75, -40))):
            f = int((frames - 1) * share)
            scene.frame_set(1 + f)
            for o in shown_things.values():
                o.hide_render = True
            for socket, name in actions.SHOWN.get(clip, {}).items():
                at, turn, size = things[clip][socket]
                o = shown_things[name]
                o.hide_render = False
                o.matrix_world = Matrix.Translation(at[f]) @ Matrix(turn[f]).to_4x4() @ Matrix.Scale(1 if size is None else size[f], 4)
            a = math.radians(angle)
            cam.location, cam.rotation_euler = (4 * math.sin(a), -4 * math.cos(a), 0.98 + 1.0), (math.radians(76), 0, a)
            scene.render.filepath = os.path.join(PREVIEW, f"{SEX}-{clip}-{k}.png")
            bpy.ops.render.render(write_still=True)
    if ONLY:
        sys.exit(0)

rig.animation_data.action = None
for clip, (action, frames) in made.items():
    track = rig.animation_data.nla_tracks.new()
    track.name = clip
    track.strips.new(clip, 1, action).name = clip
bpy.ops.object.select_all(action="DESELECT")
for o in [rig, *(m for pair in meshes.values() for m in pair)]:
    o.hide_set(False)
    o.select_set(True)
bpy.context.view_layer.objects.active = rig
bpy.ops.export_scene.fbx(
    filepath=os.path.join(OUT, f"Human{SEX}.fbx"), use_selection=True, object_types={"ARMATURE", "MESH"},
    apply_scale_options="FBX_SCALE_ALL", axis_forward="-Z", axis_up="Y", colors_type="LINEAR",
    use_armature_deform_only=True, add_leaf_bones=False, mesh_smooth_type="FACE", path_mode="STRIP",
    bake_anim=True, bake_anim_use_nla_strips=True, bake_anim_use_all_actions=False, bake_anim_simplify_factor=0.1,
)
print("written", os.path.getsize(os.path.join(OUT, f"Human{SEX}.fbx")), "bytes")
