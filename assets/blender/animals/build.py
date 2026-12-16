"""Build rigged, animated low-poly animals for Srishti: deer, boar, wolf, rabbit.

Run inside Blender (5.3+) or with the `bpy` module:
    python build.py <out_dir>
Writes srishti-animals.blend and one <species>.glb (web client) and <Species>.fbx (Unity client) per
animal into out_dir.

Each animal: one skinned mesh (skin-modifier hull, subdivided once), one material driven by a
vertex colour attribute, a deform-only armature with every bone's local X = world X so pitch is
a rotation about X, and five in-place clips at 30 fps: idle, walk, run, graze, sleep.
Blender front is -Y (glTF +Z after export), up is +Z, metres.
"""
import json
import math
import os
import sys

import bpy
from mathutils import Matrix, Quaternion, Vector

FPS = 30
OUT = sys.argv[-1] if len(sys.argv) > 1 and not sys.argv[-1].endswith(".py") else os.path.abspath("out")
os.makedirs(OUT, exist_ok=True)


def P(f, z, x=0.0):
    """Point from forward distance f (m), height z, side x. Blender forward is -Y."""
    return Vector((x, -f, z))


# ---------------------------------------------------------------- species definitions
# L: hip-to-shoulder length, H: back height, w: half track width, leg radii, neck/head sizes.
SPECIES = {
    "deer": dict(
        L=0.85, H=0.95, w=0.11, body_r=(0.2, 0.24), neck=(0.42, 1.05), head_len=0.3, head_r=0.075,
        leg_r=(0.065, 0.035, 0.025), tail=0.12, tail_r=0.04, ears=(0.16, 0.035, 0.7), hoof=True,
        colours=dict(coat=(0.33, 0.15, 0.06), belly=(0.62, 0.48, 0.33), legs=(0.26, 0.13, 0.06),
                     feet=(0.03, 0.025, 0.02), tail=(0.85, 0.82, 0.76), nose=(0.04, 0.03, 0.03),
                     ears=(0.3, 0.15, 0.07)),
        gait=dict(walk_T=1.1, walk_A=0.32, run_T=0.55, run_A=0.62), antlers=True,
    ),
    "boar": dict(
        L=0.78, H=0.72, w=0.12, body_r=(0.27, 0.3), neck=(0.16, 0.45), head_len=0.34, head_r=0.11,
        leg_r=(0.075, 0.045, 0.035), tail=0.14, tail_r=0.025, ears=(0.09, 0.04, 0.9), hoof=True,
        colours=dict(coat=(0.1, 0.07, 0.045), belly=(0.15, 0.11, 0.075), legs=(0.07, 0.05, 0.035),
                     feet=(0.02, 0.018, 0.015), tail=(0.06, 0.04, 0.03), nose=(0.3, 0.19, 0.17),
                     ears=(0.09, 0.06, 0.04), tusk=(0.8, 0.75, 0.62)),
        gait=dict(walk_T=0.9, walk_A=0.3, run_T=0.42, run_A=0.55), tusks=True, hump=0.35,
    ),
    "wolf": dict(
        L=0.72, H=0.78, w=0.09, body_r=(0.15, 0.19), neck=(0.3, 0.65), head_len=0.3, head_r=0.08,
        leg_r=(0.055, 0.035, 0.03), tail=0.42, tail_r=0.06, ears=(0.11, 0.045, 0.25), hoof=False,
        colours=dict(coat=(0.22, 0.21, 0.19), belly=(0.55, 0.53, 0.49), legs=(0.32, 0.3, 0.27),
                     feet=(0.26, 0.24, 0.22), tail=(0.12, 0.115, 0.11), nose=(0.03, 0.03, 0.03),
                     ears=(0.16, 0.15, 0.14)),
        gait=dict(walk_T=0.95, walk_A=0.34, run_T=0.5, run_A=0.62),
    ),
    "rabbit": dict(
        L=0.17, H=0.2, w=0.05, body_r=(0.085, 0.1), neck=(0.07, 0.6), head_len=0.08, head_r=0.045,
        leg_r=(0.035, 0.018, 0.015), tail=0.04, tail_r=0.03, ears=(0.11, 0.022, 0.2), hoof=False,
        colours=dict(coat=(0.3, 0.22, 0.14), belly=(0.75, 0.72, 0.66), legs=(0.28, 0.2, 0.13),
                     feet=(0.6, 0.56, 0.5), tail=(0.85, 0.84, 0.8), nose=(0.35, 0.2, 0.2),
                     ears=(0.28, 0.2, 0.13)),
        gait=dict(walk_T=0.6, walk_A=0.3, run_T=0.36, run_A=0.6), hopper=True, rear=0.45,
    ),
}


# ---------------------------------------------------------------- skeleton layout
def layout(s):
    L, H, w = s["L"], s["H"], s["w"]
    hops = s.get("hopper", False)
    n = {}
    hip_z = H - s["body_r"][1] * 0.35
    n["hips"] = P(-L / 2, H * (0.95 if not hops else 1.05))
    n["mid"] = P(0, H * (1.0 if not hops else 1.0))
    n["chest"] = P(L / 2, H * (1.0 if not hops else 0.9))
    nl, na = s["neck"]
    n["neck"] = n["chest"] + Vector((0, -nl * math.cos(na), nl * math.sin(na)))
    hd = s["head_len"]
    n["snout"] = n["neck"] + Vector((0, -hd * 0.92, -hd * 0.38))
    n["tail0"] = n["hips"] + Vector((0, s["body_r"][0] * 0.9, 0.0))
    ta = 0.55 if not hops else 0.0
    n["tail1"] = n["tail0"] + Vector((0, s["tail"] * 0.5 * math.cos(ta), -s["tail"] * 0.5 * math.sin(ta)))
    n["tail2"] = n["tail1"] + Vector((0, s["tail"] * 0.5 * math.cos(ta + 0.3), -s["tail"] * 0.5 * math.sin(ta + 0.3)))
    hf = 1.35 if hops else 1.0  # hind leg length factor
    for side, x in (("L", -w), ("R", w)):
        # Hind: hip joint, stifle (forward), hock (back), foot.
        n[f"hip.{side}"] = P(-L / 2 + 0.02 * H, hip_z, x)
        if hops:
            n[f"knee.{side}"] = P(-L / 2 + 0.35 * H, H * 0.45, x)
            n[f"hock.{side}"] = P(-L / 2 - 0.05 * H, H * 0.12, x)
            n[f"hfoot.{side}"] = P(-L / 2 + 0.35 * H, 0.012, x)
        else:
            n[f"knee.{side}"] = P(-L / 2 + 0.12 * H, H * 0.58, x)
            n[f"hock.{side}"] = P(-L / 2 - 0.1 * H, H * 0.27, x)
            n[f"hfoot.{side}"] = P(-L / 2 - 0.06 * H, 0.012, x)
        # Front: shoulder, elbow, wrist, foot.
        n[f"shoulder.{side}"] = P(L / 2 - 0.02 * H, H * (0.85 if not hops else 0.65), x)
        n[f"elbow.{side}"] = P(L / 2 - 0.08 * H, H * (0.52 if not hops else 0.38), x)
        n[f"wrist.{side}"] = P(L / 2 + 0.0 * H, H * (0.2 if not hops else 0.12), x)
        n[f"ffoot.{side}"] = P(L / 2 + 0.03 * H, 0.012, x)
        el, er, eang = s["ears"]
        side_sign = -1 if side == "L" else 1
        hdir = (n["snout"] - n["neck"]).normalized()
        base = n["neck"] + hdir * (s["head_len"] * 0.05) + Vector((side_sign * s["head_r"] * 0.5, 0.0, s["head_r"] * 0.8))
        n[f"ear0.{side}"] = base
        n[f"ear1.{side}"] = base + Vector((side_sign * el * math.sin(eang) * 0.6, el * 0.35, el * math.cos(eang)))
    return n, hf


# Bones: name, head node, tail node, parent.
BONES = [
    ("Root", None, None, None),
    ("Pelvis", "hips", "mid", "Root"),
    ("Chest", "mid", "chest", "Pelvis"),
    ("Neck", "chest", "neck", "Chest"),
    ("Head", "neck", "snout", "Neck"),
    ("Tail1", "tail0", "tail1", "Pelvis"),
    ("Tail2", "tail1", "tail2", "Tail1"),
]
for _s in ("L", "R"):
    BONES += [
        (f"Thigh.{_s}", f"hip.{_s}", f"knee.{_s}", "Pelvis"),
        (f"Shin.{_s}", f"knee.{_s}", f"hock.{_s}", f"Thigh.{_s}"),
        (f"HindFoot.{_s}", f"hock.{_s}", f"hfoot.{_s}", f"Shin.{_s}"),
        (f"UpperArm.{_s}", f"shoulder.{_s}", f"elbow.{_s}", "Chest"),
        (f"Forearm.{_s}", f"elbow.{_s}", f"wrist.{_s}", f"UpperArm.{_s}"),
        (f"FrontFoot.{_s}", f"wrist.{_s}", f"ffoot.{_s}", f"Forearm.{_s}"),
        (f"Ear.{_s}", f"ear0.{_s}", f"ear1.{_s}", "Head"),
    ]

# Colour role per bone (lower legs and feet differ; belly decided by height).
ROLE = {"Head": "coat", "Neck": "coat", "Pelvis": "coat", "Chest": "coat", "Tail1": "coat", "Tail2": "tail"}
for _s in ("L", "R"):
    ROLE.update({f"Thigh.{_s}": "coat", f"UpperArm.{_s}": "coat", f"Shin.{_s}": "legs", f"Forearm.{_s}": "legs",
                 f"HindFoot.{_s}": "feet", f"FrontFoot.{_s}": "feet", f"Ear.{_s}": "ears"})


def skin_graph(s, n):
    """Vertices, edges and skin radii for the body hull."""
    verts, edges, radii = [], [], []
    index = {}

    def v(name, r, pos=None):
        index[name] = len(verts)
        verts.append(pos if pos is not None else n[name])
        radii.append(r if isinstance(r, tuple) else (r, r))
        return index[name]

    def e(a, b):
        edges.append((index[a], index[b]))

    nr = s["head_r"] * 1.05
    # Neck: from inside the chest to inside the skull.
    v("chest", nr * 1.4)
    v("neckmid", (nr * 1.2, nr * 1.2), (n["chest"] + n["neck"]) / 2)
    v("neck", nr * 0.95)
    e("chest", "neckmid"); e("neckmid", "neck")
    index["hips_t"] = len(verts); verts.append(n["hips"]); radii.append((s["tail_r"] * 1.2,) * 2)
    index["hips"] = index["hips_t"]
    v("tail0", s["tail_r"]); v("tail1", s["tail_r"] * 1.0); v("tail2", s["tail_r"] * 0.55)
    e("hips", "tail0"); e("tail0", "tail1"); e("tail1", "tail2")
    lr = s["leg_r"]
    for side in ("L", "R"):
        v(f"hip.{side}", lr[0] * 1.3); v(f"knee.{side}", lr[0]); v(f"hock.{side}", lr[1]); v(f"hfoot.{side}", lr[2])
        e(f"hip.{side}", f"knee.{side}"); e(f"knee.{side}", f"hock.{side}"); e(f"hock.{side}", f"hfoot.{side}")
        v(f"shoulder.{side}", lr[0] * 1.2); v(f"elbow.{side}", lr[0] * 0.85); v(f"wrist.{side}", lr[1]); v(f"ffoot.{side}", lr[2])
        e(f"shoulder.{side}", f"elbow.{side}"); e(f"elbow.{side}", f"wrist.{side}"); e(f"wrist.{side}", f"ffoot.{side}")
        er = s["ears"][1]
        v(f"ear0.{side}", (er, er * 0.5)); v(f"ear1.{side}", er * 0.25)
        e(f"ear0.{side}", f"ear1.{side}")
    # One root per connected piece.
    roots = {index["chest"], index["hips"]}
    for side in ("L", "R"):
        roots |= {index[f"hip.{side}"], index[f"shoulder.{side}"], index[f"ear0.{side}"]}
    return verts, edges, radii, roots


def seg_dist(p, a, b):
    ab = b - a
    t = max(0.0, min(1.0, (p - a).dot(ab) / max(ab.length_squared, 1e-12)))
    return (a + ab * t - p).length


def build(name, s):
    n, _ = layout(s)
    col = bpy.data.collections.new(name.capitalize())
    bpy.context.scene.collection.children.link(col)

    # ---- armature
    arm_data = bpy.data.armatures.new(f"{name}_rig")
    rig = bpy.data.objects.new(f"{name.capitalize()}_Rig", arm_data)
    col.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")
    eb = {}
    for bname, h, t, parent in BONES:
        b = arm_data.edit_bones.new(bname)
        if h is None:
            b.head, b.tail = Vector((0, 0, 0)), Vector((0, 0, s["H"] * 0.25))
        else:
            b.head, b.tail = n[h].copy(), n[t].copy()
        # Local X = world X: z axis = X x y.
        y = (b.tail - b.head).normalized()
        z = Vector((1, 0, 0)).cross(y)
        if z.length < 1e-4:
            z = Vector((0, 0, 1))
        b.align_roll(z.normalized())
        if parent:
            b.parent = eb[parent]
            b.use_connect = False
        # Root is exported (deform) so body bob and the sleeping drop survive; it has no weights.
        b.use_deform = True
        eb[bname] = b
    bpy.ops.object.mode_set(mode="OBJECT")
    rest = {b.name: (b.head_local.copy(), b.tail_local.copy()) for b in arm_data.bones}

    # ---- mesh hull
    verts, edges, radii, roots = skin_graph(s, n)
    me = bpy.data.meshes.new(f"{name}_graph")
    me.from_pydata([tuple(v) for v in verts], edges, [])
    hull = bpy.data.objects.new(f"{name}_graph", me)
    col.objects.link(hull)
    sk = hull.modifiers.new("skin", "SKIN")
    sk.use_smooth_shade = True
    sk.branch_smoothing = 0.6
    for i, r in enumerate(radii):
        hull.data.skin_vertices[0].data[i].radius = r
        hull.data.skin_vertices[0].data[i].use_root = i in roots
    sub = hull.modifiers.new("sub", "SUBSURF")
    sub.levels = 1
    sub.render_levels = 1
    dg = bpy.context.evaluated_depsgraph_get()
    body = bpy.data.meshes.new_from_object(hull.evaluated_get(dg))
    bpy.data.objects.remove(hull)
    bpy.data.meshes.remove(me)

    obj = bpy.data.objects.new(name.capitalize(), body)
    col.objects.link(obj)

    import bmesh

    def ellipsoid(center, axis_f, rx, rf, rz, shape, segs=16, rings=10):
        """Ellipsoid along unit forward axis_f; shape(u) scales the cross-section, u in -1..1 back to front."""
        bm = bmesh.new()
        bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=1.0)
        side = Vector((1, 0, 0))
        up = axis_f.cross(side).normalized() * -1
        if up.z < 0:
            up = -up
        for vv in bm.verts:
            x, y, z = vv.co  # sphere pole axis is z; use z as the long axis
            u = z
            k = shape(u)
            vv.co = center + axis_f * (u * rf) + side * (x * rx * k[0]) + up * (y * rz * k[1]) + up * k[2] * rz
        m = bpy.data.meshes.new("part")
        bm.to_mesh(m)
        bm.free()
        o = bpy.data.objects.new("part", m)
        col.objects.link(o)
        return o

    fwd = (n["chest"] - n["hips"]).normalized()
    torso_c = (n["hips"] + n["chest"]) / 2 + Vector((0, 0, -s["body_r"][1] * 0.15))
    hump = s.get("hump", 0.0)
    rear = s.get("rear", 0.0)
    torso = ellipsoid(
        torso_c, fwd, s["body_r"][0], (n["chest"] - n["hips"]).length / 2 + s["body_r"][0] * 0.95, s["body_r"][1],
        lambda u: (1 + rear * (-u) * 0.5, 1 + hump * u * 0.5 + rear * (-u) * 0.5, hump * max(0.0, u) * 0.25),
    )
    hd = (n["snout"] - n["neck"])
    head_c = n["neck"] + hd * 0.45
    head = ellipsoid(
        head_c, hd.normalized(), s["head_r"] * 0.95, hd.length * 0.62, s["head_r"],
        lambda u: (1 - 0.42 * max(0.0, u), 1 - 0.3 * max(0.0, u), -0.15 * max(0.0, u)), segs=12, rings=8,
    )
    bpy.ops.object.select_all(action="DESELECT")
    torso.select_set(True); head.select_set(True); obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active

    # Extras as separate meshes joined below: eyes, antlers, tusks.
    extras = []

    def add_part(mesh_data, role, bone):
        o = bpy.data.objects.new(f"{name}_{role}", mesh_data)
        col.objects.link(o)
        extras.append((o, role, bone))

    def ico(center, r, subdiv=1):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=r)
        bmesh.ops.translate(bm, verts=bm.verts, vec=center)
        m = bpy.data.meshes.new("part")
        bm.to_mesh(m)
        bm.free()
        return m

    def cone(a, b, r1, r2, segs=6):
        bm = bmesh.new()
        d = b - a
        bmesh.ops.create_cone(bm, cap_ends=True, segments=segs, radius1=r1, radius2=r2, depth=d.length)
        rot = d.to_track_quat("Z", "Y").to_matrix().to_4x4()
        bmesh.ops.transform(bm, matrix=Matrix.Translation((a + b) / 2) @ rot, verts=bm.verts)
        m = bpy.data.meshes.new("part")
        bm.to_mesh(m)
        bm.free()
        return m

    hr = s["head_r"]
    head_dir = (n["snout"] - n["neck"]).normalized()
    for x in (-1, 1):
        c = n["neck"] + head_dir * (s["head_len"] * 0.3) + Vector((x * hr * 0.78, 0, hr * 0.35))
        add_part(ico(c, hr * 0.17), "eye", "Head")
    # Nose tip.
    add_part(ico(n["neck"] + (n["snout"] - n["neck"]) * 1.04 + Vector((0, 0, -hr * 0.05)), hr * 0.2), "nose", "Head")
    if s.get("antlers"):
        for x in (-1, 1):
            a = n["neck"] + Vector((x * hr * 0.45, 0.0, hr * 0.85))
            b = a + Vector((x * 0.1, 0.06, 0.24))
            add_part(cone(a, b, 0.016, 0.008), "antler", "Head")
            c = a + (b - a) * 0.55
            add_part(cone(c, c + Vector((x * 0.02, -0.08, 0.08)), 0.011, 0.005), "antler", "Head")
            d = b + Vector((x * 0.05, -0.03, 0.09))
            add_part(cone(b, d, 0.009, 0.004), "antler", "Head")
    if s.get("tusks"):
        for x in (-1, 1):
            a = n["snout"] + Vector((x * hr * 0.5, 0.02, -hr * 0.15))
            add_part(cone(a, a + Vector((x * 0.02, -0.04, 0.07)), 0.013, 0.003), "tusk", "Head")

    # ---- weights: inverse distance to the three nearest bone segments; colours by region
    deform = [b for b in arm_data.bones if b.use_deform and b.name != "Root"]
    belly_z = s["H"] - s["body_r"][1] * 0.45
    cols = s["colours"]
    fixed = {"eye": (0.01, 0.01, 0.01), "antler": (0.42, 0.33, 0.22), "tusk": cols.get("tusk", (0.8, 0.75, 0.62))}

    def paint(o, roles):
        attr = o.data.color_attributes.new("Col", "BYTE_COLOR", "CORNER")
        for poly in o.data.polygons:
            for li in poly.loop_indices:
                role = roles[o.data.loops[li].vertex_index]
                c = fixed.get(role) or cols.get(role) or cols["coat"]
                attr.data[li].color = (*c, 1.0)

    groups = {b.name: obj.vertex_groups.new(name=b.name) for b in deform}
    roles = []
    for v in obj.data.vertices:
        p = v.co
        ds = sorted((seg_dist(p, *rest[b.name]), b.name) for b in deform)
        near = ds[:3]
        ws = [1.0 / max(d, 1e-3) ** 5 for d, _ in near]
        tot = sum(ws)
        for (d, bn), wgt in zip(near, ws):
            if wgt / tot > 0.02:
                groups[bn].add([v.index], wgt / tot, "REPLACE")
        role = ROLE[near[0][1]]
        if role == "coat" and near[0][1] in ("Pelvis", "Chest") and p.z < belly_z:
            role = "belly"
        if near[0][1] == "Head" and (p - n["snout"]).length < s["head_r"] * 0.7:
            role = "nose"
        roles.append(role)
    paint(obj, roles)
    for o, role, bone in extras:
        o.vertex_groups.new(name=bone).add(list(range(len(o.data.vertices))), 1.0, "REPLACE")
        paint(o, [role] * len(o.data.vertices))

    bpy.ops.object.select_all(action="DESELECT")
    for o, _, _ in extras:
        o.select_set(True)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = name.capitalize()
    obj.data.name = name.capitalize()
    for p in obj.data.polygons:
        p.use_smooth = True
    obj.data.color_attributes.active_color = obj.data.color_attributes["Col"]

    mat = bpy.data.materials.new(f"M_{name.capitalize()}")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    vc = nt.nodes.new("ShaderNodeVertexColor")
    vc.layer_name = "Col"
    bsdf.inputs["Base Color"].default_value = (1, 1, 1, 1)
    bsdf.inputs["Roughness"].default_value = 0.85
    nt.links.new(vc.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    obj.data.materials.append(mat)

    obj.parent = rig
    mod = obj.modifiers.new("Armature", "ARMATURE")
    mod.object = rig
    return rig, obj


# ---------------------------------------------------------------- animation
def qx(a):
    return Quaternion((1, 0, 0), a)


def qz(a):
    return Quaternion((0, 0, 1), a)


def qy(a):
    return Quaternion((0, 1, 0), a)


def sin(x):
    return math.sin(2 * math.pi * x)


def cos(x):
    return math.cos(2 * math.pi * x)


def pose_fn(clip, s):
    """Return (frames, fn(t in 0..1, pose dict)) for a clip. Pose: bone -> (quat, loc)."""
    g = s["gait"]
    hops = s.get("hopper", False)
    H = s["H"]

    def legs(pose, t, A, phases, lift, knee_bias=0.0):
        # Positive X rotation swings a downward bone backwards; forward swing is negative.
        for bone, ph in phases.items():
            side = bone.split(".")[1]
            hind = bone.startswith("Thigh")
            u = t + ph
            swing = -A * sin(u)
            up = max(0.0, cos(u))  # lifting while the leg swings forward
            if hind:
                pose[f"Thigh.{side}"] = (qx(swing), None)
                pose[f"Shin.{side}"] = (qx(-lift * up * 0.6 - knee_bias), None)
                pose[f"HindFoot.{side}"] = (qx(lift * up * 0.9 + knee_bias), None)
            else:
                pose[f"UpperArm.{side}"] = (qx(swing), None)
                pose[f"Forearm.{side}"] = (qx(lift * up * 1.1), None)
                pose[f"FrontFoot.{side}"] = (qx(lift * up * 0.5), None)

    if clip == "idle":
        T = 4.0

        def f(t, pose):
            pose["Chest"] = (qx(0.015 * sin(t * 2)), None)
            pose["Neck"] = (qx(-0.05 + 0.06 * sin(t)) @ qz(0.25 * sin(t + 0.1) * (1 if t < 0.5 else 0.6)), None)
            pose["Head"] = (qx(0.08 * sin(t * 2 + 0.3)), None)
            pose["Tail1"] = (qz(0.25 * sin(t * 3)), None)
            pose["Tail2"] = (qz(0.2 * sin(t * 3 - 0.15)), None)
            flick = math.exp(-(((t - 0.62) * 30) ** 2))
            pose["Ear.L"] = (qx(-0.4 * flick), None)
            pose["Ear.R"] = (qx(0.2 * math.exp(-(((t - 0.2) * 30) ** 2))), None)
            pose["Root"] = (Quaternion(), Vector((0, 0.004 * H * sin(t * 2), 0)))
        return T, f

    if clip == "walk":
        T = g["walk_T"]
        if hops:
            return pose_fn("run", dict(s, gait=dict(run_T=T, run_A=g["walk_A"])))

        def f(t, pose):
            legs(pose, t, g["walk_A"], {"Thigh.L": 0.0, "UpperArm.L": 0.25, "Thigh.R": 0.5, "UpperArm.R": 0.75}, 0.7)
            pose["Root"] = (Quaternion(), Vector((0, 0.012 * H * cos(t * 2), 0)))
            pose["Pelvis"] = (qz(0.04 * sin(t)) @ qy(0.03 * sin(t)), None)
            pose["Neck"] = (qx(0.05 * sin(t * 2 + 0.2)), None)
            pose["Tail1"] = (qz(0.15 * sin(t)), None)
        return T, f

    if clip == "run":
        T = g["run_T"]
        A = g["run_A"]

        def f(t, pose):
            if hops:
                ph = {"Thigh.L": 0.0, "Thigh.R": 0.02, "UpperArm.L": 0.45, "UpperArm.R": 0.5}
            else:
                ph = {"Thigh.L": 0.0, "Thigh.R": 0.1, "UpperArm.L": 0.5, "UpperArm.R": 0.6}
            legs(pose, t, A, ph, 1.0)
            flex = 0.12 * sin(t + 0.1)
            pose["Pelvis"] = (qx(flex), None)
            pose["Chest"] = (qx(-2 * flex), None)
            pose["Neck"] = (qx(0.25 + flex), None)
            pose["Root"] = (Quaternion(), Vector((0, 0.05 * H * max(0.0, sin(t * 2 + 0.15)), 0)))
            pose["Tail1"] = (qx(-0.3 + 0.2 * sin(t)), None)
            pose["Ear.L"] = (qx(-0.5), None)
            pose["Ear.R"] = (qx(-0.5), None)
        return T, f

    if clip == "graze":
        T = 3.0

        def f(t, pose):
            reach = 1.0 if not hops else 0.5
            pose["Neck"] = (qx(reach * (1.05 if s["neck"][1] > 0.6 else 0.7) + 0.04 * sin(t * 3)), None)
            pose["Head"] = (qx(0.35 + 0.1 * max(0.0, sin(t * 6))), None)
            pose["Chest"] = (qx(0.08), None)
            pose["UpperArm.L"] = (qx(-0.08), None)
            pose["UpperArm.R"] = (qx(0.06), None)
            pose["Tail1"] = (qz(0.3 * sin(t * 2)), None)
            pose["Ear.L"] = (qx(-0.2 * sin(t)), None)
        return T, f

    if clip == "sleep":
        T = 5.0

        def f(t, pose):
            b = 0.02 * sin(t * 2)
            drop = H * (0.62 if not hops else 0.45)
            pose["Root"] = (Quaternion(), Vector((0, -drop, 0)))
            for side in ("L", "R"):
                pose[f"Thigh.{side}"] = (qx(-1.15), None)
                pose[f"Shin.{side}"] = (qx(2.1), None)
                pose[f"HindFoot.{side}"] = (qx(-1.2), None)
                pose[f"UpperArm.{side}"] = (qx(1.0), None)
                pose[f"Forearm.{side}"] = (qx(-2.3), None)
                pose[f"FrontFoot.{side}"] = (qx(0.6), None)
                pose[f"Ear.{side}"] = (qx(-0.9), None)
            pose["Chest"] = (qx(b), None)
            pose["Neck"] = (qx(0.55) @ qz(0.55), None)
            pose["Head"] = (qx(0.25), None)
            pose["Tail1"] = (qz(0.8), None)
            pose["Tail2"] = (qz(0.6), None)
        return T, f
    raise ValueError(clip)


CLIPS = ["idle", "walk", "run", "graze", "sleep"]
LEGS = {
    "Thigh.L": ("Thigh.L", "Shin.L", "HindFoot.L"),
    "Thigh.R": ("Thigh.R", "Shin.R", "HindFoot.R"),
    "UpperArm.L": ("UpperArm.L", "Forearm.L", "FrontFoot.L"),
    "UpperArm.R": ("UpperArm.R", "Forearm.R", "FrontFoot.R"),
}
# Metres per second over the ground at the clip's own pace; the clients' clip choice uses the same numbers.
PACE = {"deer": (0.98, 3.6), "boar": (0.85, 3.2), "wolf": (0.99, 3.3), "rabbit": (0.47, 1.5)}


def steps(clip, s):
    """When each foot lands (share of the cycle), how long it stays down, and how high it is lifted."""
    if s.get("hopper"):
        return {"Thigh.L": 0.0, "Thigh.R": 0.03, "UpperArm.L": 0.45, "UpperArm.R": 0.53}, *((0.24, 0.2) if clip == "run" else (0.4, 0.12))
    if clip == "walk":
        return {"Thigh.L": 0.0, "UpperArm.L": 0.25, "Thigh.R": 0.5, "UpperArm.R": 0.75}, 0.62, 0.1
    return {"Thigh.L": 0.0, "Thigh.R": 0.1, "UpperArm.L": 0.42, "UpperArm.R": 0.54}, 0.28, 0.22


def plant(rig, clip, s, t, speed, T, drop):
    """
    Bends the legs so that a foot on the ground goes back exactly as fast as the body goes forward (-Y).
    The body must be posed already; it is lowered by `drop`. Returns how far the worst leg falls short.
    """
    lands, down, lift = steps(clip, s)
    H = s["H"]
    stride = speed * T * down
    bones = rig.pose.bones
    bones["Root"].location.y -= drop
    bpy.context.view_layer.update()
    short = 0.0
    for leg, at in lands.items():
        upper, lower, foot = (bones[b] for b in LEGS[leg])
        u = (t - at) % 1.0
        if u < down:
            y, up = stride * (u / down - 0.5), 0.0
        else:
            # Forward through the air, leaving and meeting the ground at its speed.
            w = (u - down) / (1 - down)
            m = stride / down * (1 - down)
            a, b = stride / 2, -stride / 2
            y = (2 * w**3 - 3 * w**2 + 1) * a + (w**3 - 2 * w**2 + w) * m + (3 * w**2 - 2 * w**3) * b + (w**3 - w**2) * m
            up = math.sin(math.pi * w) ** 2
        tip = foot.bone.tail_local + Vector((0, y, lift * H * up))
        tilt = math.atan2(y, upper.bone.head_local.z) + up * (0.9 if leg.startswith("Upper") else 0.6)
        ankle = tip - Matrix.Rotation(tilt, 3, "X") @ (foot.bone.tail_local - foot.bone.head_local)
        hip = upper.head.copy()
        l1, l2 = upper.bone.length, lower.bone.length
        way = ankle - hip
        way.x = 0
        far = way.length
        short = max(short, far - 0.998 * (l1 + l2))
        d = min(max(far, abs(l1 - l2) * 1.02), 0.998 * (l1 + l2))
        # The joint bends to the side it has at rest.
        rest = lower.bone.head_local - upper.bone.head_local
        line = foot.bone.head_local - upper.bone.head_local
        side = 1 if line.y * rest.z - line.z * rest.y > 0 else -1
        bend = math.acos(max(-1, min(1, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))))
        one = Matrix.Rotation(side * bend, 3, "X") @ way.normalized()
        knee = hip + one * l1
        end = hip + way.normalized() * d
        for bone, head, to in ((upper, hip, knee), (lower, knee, end), (foot, end, end + (tip - ankle))):
            was = bone.bone.tail_local - bone.bone.head_local
            turn = math.atan2(to.z - head.z, to.y - head.y) - math.atan2(was.z, was.y)
            bone.matrix = Matrix.Translation(head) @ (Matrix.Rotation(turn, 3, "X") @ bone.bone.matrix_local.to_3x3()).to_4x4()
            bpy.context.view_layer.update()
    return short


def animate(rig, obj, s):
    rig.animation_data_create()
    ad = rig.animation_data
    info = {}
    names = [b.name for b in rig.pose.bones]

    def stand(f, t):
        pose = {}
        f(t, pose)
        for bn in names:
            pb = rig.pose.bones[bn]
            q, loc = pose.get(bn, (Quaternion(), None))
            pb.rotation_mode = "QUATERNION"
            pb.rotation_quaternion = q
            pb.location = loc if loc is not None else Vector((0, 0, 0))

    for clip in CLIPS:
        T, f = pose_fn(clip, s)
        frames = max(2, round(T * FPS))
        speed = dict(zip(("walk", "run"), PACE[rig.name.split("_")[0].lower()])).get(clip)
        drop = 0.0
        if speed:
            # As low as the longest step needs.
            for _ in range(40):
                worst = 0.0
                for k in range(frames):
                    stand(f, k / frames)
                    worst = max(worst, plant(rig, clip, s, k / frames, speed, frames / FPS, drop))
                if worst < 1e-4:
                    break
                drop += max(worst * 0.5, 0.002 * s["H"])
                assert drop < 0.3 * s["H"], f"{rig.name}: the steps of {clip} are too long for the legs"
        act = bpy.data.actions.new(f"{rig.name.split('_')[0]}_{clip}")
        ad.action = act
        for k in range(frames + 1):  # last frame repeats the first: seamless loops
            stand(f, (k % frames) / frames)
            if speed:
                plant(rig, clip, s, (k % frames) / frames, speed, frames / FPS, drop)
            for bn in names:
                pb = rig.pose.bones[bn]
                pb.keyframe_insert("rotation_quaternion", frame=k + 1)
                pb.keyframe_insert("location", frame=k + 1)
        info[clip] = {"frames": frames + 1, "seconds": frames / FPS, "lowered": round(drop / s["H"], 3)}
        ad.action = None
        tr = ad.nla_tracks.new()
        tr.name = clip
        st = tr.strips.new(clip, 1, act)
        st.name = clip
        st.use_animated_influence = False
        st.influence = 1.0
        tr.mute = True
    return info


def measure(rig, obj, s):
    """Ground speed of the walk and run (from the planted foot), and lowest point per clip."""
    ad = rig.animation_data
    out = {}
    for tr in ad.nla_tracks:
        clip = tr.name
        st = tr.strips[0]
        ad.action = st.action
        lo = 1e9
        foot = []
        for fr in range(int(st.frame_start), int(st.frame_end) + 1):
            bpy.context.scene.frame_set(fr)
            dg = bpy.context.evaluated_depsgraph_get()
            ev = obj.evaluated_get(dg)
            m = ev.to_mesh()
            lo = min(lo, min((obj.matrix_world @ v.co).z for v in m.vertices))
            ev.to_mesh_clear()
            pb = rig.pose.bones["HindFoot.L"]
            foot.append((rig.matrix_world @ pb.tail).copy())
        # Stance: foot near the ground moving backwards. Speed = backward foot speed then.
        vs = []
        for a, b in zip(foot, foot[1:]):
            if min(a.z, b.z) < 0.03 * s["H"] + 0.02:
                vs.append((b.y - a.y) * FPS)
        speed = sorted(vs)[len(vs) // 2] if vs else 0.0
        out[clip] = {"min_z": round(lo, 4), "foot_speed": round(speed, 3)}
    ad.action = None
    return out


def export(name, rig, obj, path):
    bpy.ops.object.select_all(action="DESELECT")
    rig.select_set(True)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = rig
    ad = rig.animation_data
    ad.action = None
    for tr in ad.nla_tracks:
        tr.mute = False
    bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=False,
        export_animations=True, export_animation_mode="NLA_TRACKS", export_force_sampling=True, export_frame_step=1,
        export_anim_slide_to_zero=True, export_def_bones=True, export_skins=True, export_influence_nb=4,
        export_all_influences=False, export_reset_pose_bones=True, export_rest_position_armature=True,
        export_optimize_animation_size=True, export_leaf_bone=False, export_materials="EXPORT",
        export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_texcoords=False, export_normals=True,
        export_image_format="NONE",
    )
    export_fbx(name, rig, obj, os.path.join(os.path.dirname(path), f"{name.capitalize()}.fbx"))
    for tr in ad.nla_tracks:
        tr.mute = True


def export_fbx(name, rig, obj, path):
    """The same model for Unity. The alpha of its colours tells the part, in eighths: 0 coat, 1 underside, 2 the rest."""
    cols = SPECIES[name]["colours"]
    colour = obj.data.color_attributes["Col"]
    before = [tuple(d.color) for d in colour.data]
    parts = {"coat": 0, "legs": 0, "ears": 0, "belly": 1, "tail": 1}

    def part_of(c):
        near = min(cols, key=lambda k: sum((a - b) ** 2 for a, b in zip(c, cols[k])))
        return parts.get(near, 2) if sum((a - b) ** 2 for a, b in zip(c, cols[near])) < 1e-3 else 2

    for d, c in zip(colour.data, before):
        d.color = (*c[:3], part_of(c) / 8)
    # A thinned version for animals farther away.
    far = obj.copy()
    far.data = obj.data.copy()
    bpy.context.scene.collection.objects.link(far)
    thin = far.modifiers.new("thin", "DECIMATE")
    thin.ratio = 0.3
    bpy.context.view_layer.objects.active = far
    bpy.ops.object.modifier_move_to_index(modifier="thin", index=0)
    bpy.ops.object.modifier_apply(modifier="thin")
    own = obj.name
    obj.name, far.name = f"{own}_LOD0", f"{own}_LOD1"
    far.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.export_scene.fbx(
        filepath=path, use_selection=True, object_types={"ARMATURE", "MESH"},
        apply_scale_options="FBX_SCALE_ALL", axis_forward="-Z", axis_up="Y", colors_type="LINEAR",
        use_armature_deform_only=True, add_leaf_bones=False, mesh_smooth_type="FACE", path_mode="STRIP",
        bake_anim=True, bake_anim_use_nla_strips=True, bake_anim_use_all_actions=False, bake_anim_simplify_factor=0.1,
    )
    mesh = far.data
    bpy.data.objects.remove(far)
    bpy.data.meshes.remove(mesh)
    obj.name = own
    for d, c in zip(colour.data, before):
        d.color = c


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.fps = FPS
    report = {}
    for name, s in SPECIES.items():
        rig, obj = build(name, s)
        clips = animate(rig, obj, s)
        m = measure(rig, obj, s)
        # Lift or lower sleep so the lowest point rests on the ground.
        tris = sum(len(p.vertices) - 2 for p in obj.data.polygons)
        report[name] = {"tris": tris, "verts": len(obj.data.vertices), "bones": len([b for b in rig.data.bones if b.use_deform]),
                        "clips": {c: {**clips[c], **m[c]} for c in clips}}
        export(name, rig, obj, os.path.join(OUT, f"{name}.glb"))
    sc.frame_set(1)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "srishti-animals.blend"))
    with open(os.path.join(OUT, "report.json"), "w") as fh:
        json.dump(report, fh, indent=1)
    print(json.dumps(report, indent=1))


main()
