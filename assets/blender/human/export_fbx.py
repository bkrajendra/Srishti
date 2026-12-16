"""Export the human from its Blender project as Human.fbx for the Unity client.

    blender -b --factory-startup <srishti-human.blend> --python export_fbx.py -- <out_dir>

The project itself lives outside the repository and is not changed. It follows its own text block
srishti_export_single: the parts are joined into one skinned mesh with one material, on the deform-only
Srishti_Rig, with one take per NLA track. Colours are linear vertex colours; their alpha tells the part, in
eighths, so that the client can give each person their own skin, hair and cloth. Human_LOD1 is a thinned
version of the mesh for people farther away.
"""
import os
import sys

import bpy

OUT = sys.argv[sys.argv.index("--") + 1]
PARTS = {"M_Skin": 0, "M_Hair": 1, "M_ClothDark": 2, "M_ClothLight": 3, "M_Fibre": 4}
# The clips the client plays (HumanClip in Srishti.Core); the project has more.
CLIPS = [
    "idle", "walk", "run", "walk_carry", "injured", "talk", "listen", "talk_expressive", "comfort",
    "seated_idle", "craft", "sleeping", "mourn", "forage", "gather", "eat", "drink", "chop", "build",
    "hunt_ready", "curious", "frightened", "tired", "think",
]

rig = bpy.data.objects["Srishti_Rig"]
parts = [o for o in bpy.data.objects if o.type == "MESH" and o.name.startswith("Srishti_") and o.parent == rig]
for o in bpy.context.selected_objects:
    o.select_set(False)
for o in parts:
    copy = o.copy()
    copy.data = o.data.copy()
    bpy.context.scene.collection.objects.link(copy)
    copy.select_set(True)
    bpy.context.view_layer.objects.active = copy
bpy.ops.object.join()
human = bpy.context.view_layer.objects.active
human.name = human.data.name = "Human_LOD0"
human.modifiers.clear()
human.modifiers.new("Armature", "ARMATURE").object = rig

mesh = human.data
looks = []
for m in mesh.materials:
    shader = m.node_tree.nodes.get("Principled BSDF")
    looks.append((*shader.inputs["Base Color"].default_value[:3], PARTS[m.name] / 8))
for a in list(mesh.color_attributes):
    mesh.color_attributes.remove(a)
colour = mesh.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
for p in mesh.polygons:
    for i in p.loop_indices:
        colour.data[i].color = looks[p.material_index]
    p.material_index = 0
mesh.color_attributes.active_color = colour
mesh.materials.clear()
mesh.materials.append(bpy.data.materials.new("Human"))

far = human.copy()
far.data = mesh.copy()
far.name = far.data.name = "Human_LOD1"
bpy.context.scene.collection.objects.link(far)
thin = far.modifiers.new("thin", "DECIMATE")
thin.ratio = 0.2
bpy.context.view_layer.objects.active = far
bpy.ops.object.modifier_move_to_index(modifier="thin", index=0)
bpy.ops.object.modifier_apply(modifier="thin")

rig.animation_data.action = None
tracks = {t.name: t for t in rig.animation_data.nla_tracks}
missing = [c for c in CLIPS if c not in tracks]
assert not missing, f"the project has no {missing}"
for name, track in tracks.items():
    track.mute = name not in CLIPS
bpy.context.scene.render.fps = 30

for o in bpy.context.selected_objects:
    o.select_set(False)
for o in (rig, human, far):
    o.hide_set(False)
    o.select_set(True)
bpy.context.view_layer.objects.active = rig
os.makedirs(OUT, exist_ok=True)
bpy.ops.export_scene.fbx(
    filepath=os.path.join(OUT, "Human.fbx"), use_selection=True, object_types={"ARMATURE", "MESH"},
    apply_scale_options="FBX_SCALE_ALL", axis_forward="-Z", axis_up="Y", colors_type="LINEAR",
    use_armature_deform_only=True, add_leaf_bones=False, mesh_smooth_type="FACE", path_mode="STRIP",
    bake_anim=True, bake_anim_use_nla_strips=True, bake_anim_use_all_actions=False, bake_anim_simplify_factor=0.1,
)
print("triangles", [sum(len(p.vertices) - 2 for p in m.polygons) for m in (mesh, far.data)], "bones", sum(b.use_deform for b in rig.data.bones), "clips", len(CLIPS))
