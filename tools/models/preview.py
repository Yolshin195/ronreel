"""Превью модели: импорт .glb, три точки света, рендер Cycles в PNG.

blender -b --python tools/models/preview.py -- assets/models/xmas_tree.glb preview.png
"""

import math
import sys

import bpy
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
src, out = argv[0], argv[1]
size = int(argv[2]) if len(argv) > 2 else 900

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)

# Габариты модели.
lo, hi = Vector((1e9,) * 3), Vector((-1e9,) * 3)
for o in bpy.context.scene.objects:
    if o.type == "MESH":
        for c in o.bound_box:
            w = o.matrix_world @ Vector(c)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
center = (lo + hi) / 2
radius = (hi - lo).length / 2

# Пол-подиум.
bpy.ops.mesh.primitive_cylinder_add(vertices=48, radius=radius * 1.6, depth=0.05, location=(center.x, center.y, lo.z - 0.025))
floor = bpy.context.active_object
fm = bpy.data.materials.new("floor")
fm.use_nodes = True
fm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.55, 0.6, 0.7, 1)
floor.data.materials.append(fm)

def light(kind, energy, loc, color):
    data = bpy.data.lights.new(kind, kind)
    data.energy = energy
    data.color = color
    obj = bpy.data.objects.new(kind, data)
    bpy.context.collection.objects.link(obj)
    obj.location = loc
    direction = center - Vector(loc)
    obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
    if kind == "AREA":
        data.size = radius * 1.5
    return obj

r = radius
light("AREA", 400 * r * r, center + Vector((-2.5 * r, -2.5 * r, 2.5 * r)), (1.0, 0.92, 0.82))  # основной
light("AREA", 150 * r * r, center + Vector((2.5 * r, -2.0 * r, 1.0 * r)), (0.7, 0.8, 1.0))     # заполняющий
light("AREA", 300 * r * r, center + Vector((1.5 * r, 3.0 * r, 2.0 * r)), (0.6, 0.75, 1.0))     # контровой

cam_data = bpy.data.cameras.new("cam")
cam_data.lens = 50
cam = bpy.data.objects.new("cam", cam_data)
bpy.context.collection.objects.link(cam)
cam.location = center + Vector((0.0, -3.6 * r, 0.9 * r))
cam.rotation_euler = (center - cam.location).to_track_quat("-Z", "Y").to_euler()
bpy.context.scene.camera = cam

world = bpy.data.worlds.new("w")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.02, 0.03, 0.08, 1)
world.node_tree.nodes["Background"].inputs["Strength"].default_value = 1.0
bpy.context.scene.world = world

sc = bpy.context.scene
sc.render.engine = "CYCLES"
sc.cycles.device = "CPU"
sc.cycles.samples = 160
sc.cycles.use_denoising = False
sc.render.resolution_x = size
sc.render.resolution_y = size
sc.view_settings.view_transform = "AgX"
sc.render.filepath = out
bpy.ops.render.render(write_still=True)
