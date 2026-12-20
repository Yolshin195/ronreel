"""Общие функции для моделей ronreel: сборка low-poly формы в Blender и
выгрузка в .glb. Запускается внутри Blender (`blender -b --python ...`).

Стиль: плоское затенение, небольшие фаски на рёбрах (ловят блики),
ограниченная палитра, светящиеся детали через emission.
"""

import math
import random
import sys

import bpy
import bmesh
from mathutils import Vector


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def palette(**colors):
    """Материалы из hex-цветов: palette(wood="#8A5A3C") → {"wood": material}."""
    return {k: material(k, hex_color(v)) for k, v in colors.items()}


def material(name, color, roughness=0.8, emission=None, strength=1.0, metallic=0.0):
    """Материал из цвета sRGB (0..1). emission — цвет свечения, strength — сила."""
    m = bpy.data.materials.get(name)
    if m:
        return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*srgb_to_linear(color), 1.0)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if emission is not None:
        bsdf.inputs["Emission Color"].default_value = (*srgb_to_linear(emission), 1.0)
        bsdf.inputs["Emission Strength"].default_value = strength
    return m


def srgb_to_linear(c):
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


def hex_color(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


def finish(obj, mat, bevel=0.0, segments=1):
    """Назначить материал, плоское затенение, фаска на острых рёбрах."""
    if mat is not None:
        obj.data.materials.clear()
        obj.data.materials.append(mat)
    for p in obj.data.polygons:
        p.use_smooth = False
    if bevel > 0:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = segments
        mod.limit_method = "ANGLE"
        mod.angle_limit = math.radians(30)
        mod.harden_normals = False
    return obj


def cone(name, r_bottom, r_top, height, z, verts=9, mat=None, bevel=0.0, jag=0.0, seed=0, rot=0.0, teeth=0.0):
    """Конус (основание на высоте z). jag — случайная неровность нижнего
    края, teeth — «зубцы»: каждая вторая вершина края втянута и поднята
    (кончики веток у ёлки, сосульки у снега)."""
    bpy.ops.mesh.primitive_cone_add(vertices=verts, radius1=r_bottom, radius2=r_top, depth=height,
                                    location=(0, 0, z + height / 2), rotation=(0, 0, rot))
    obj = bpy.context.active_object
    obj.name = name
    if jag > 0 or teeth > 0:
        rnd = random.Random(seed)
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        ring = [v for v in bm.verts if v.co.z < -height / 2 + 1e-4 and v.co.xy.length > 1e-4]
        ring.sort(key=lambda v: math.atan2(v.co.y, v.co.x))
        for idx, v in enumerate(ring):
            k = 1.0 + rnd.uniform(-jag, jag)
            dz = rnd.uniform(-jag, jag) * height * 0.6
            if teeth > 0 and idx % 2 == 1:
                k *= 1.0 - teeth
                dz += teeth * height * 0.5
            v.co.x *= k
            v.co.y *= k
            v.co.z += dz
        bm.to_mesh(obj.data)
        bm.free()
    if mat:
        finish(obj, mat, bevel)
    return obj


def cylinder(name, radius, height, z, verts=8, mat=None, bevel=0.0, x=0.0, y=0.0, r_top=None, segments=1):
    """Цилиндр (или усечённый конус, если задан r_top), низ на высоте z."""
    if r_top is None:
        bpy.ops.mesh.primitive_cylinder_add(vertices=verts, radius=radius, depth=height, location=(x, y, z + height / 2))
    else:
        bpy.ops.mesh.primitive_cone_add(vertices=verts, radius1=radius, radius2=r_top, depth=height,
                                        location=(x, y, z + height / 2))
    obj = bpy.context.active_object
    obj.name = name
    if mat or bevel > 0:
        finish(obj, mat, bevel, segments)
    return obj


def rotate(obj, rx=0.0, ry=0.0, rz=0.0, pivot=None):
    """Повернуть объект (градусы) вокруг своей точки или вокруг pivot."""
    from mathutils import Euler, Matrix
    bpy.context.view_layer.update()  # иначе matrix_world может быть устаревшей
    rot = Euler((math.radians(rx), math.radians(ry), math.radians(rz))).to_matrix().to_4x4()
    p = Vector(pivot) if pivot is not None else obj.location.copy()
    obj.matrix_world = Matrix.Translation(p) @ rot @ Matrix.Translation(-p) @ obj.matrix_world
    return obj


def torus(name, major, minor, loc, mat=None, rot=(0, 0, 0), major_seg=12, minor_seg=6):
    bpy.ops.mesh.primitive_torus_add(major_radius=major, minor_radius=minor, major_segments=major_seg,
                                     minor_segments=minor_seg, location=loc,
                                     rotation=tuple(math.radians(a) for a in rot))
    obj = bpy.context.active_object
    obj.name = name
    if mat:
        finish(obj, mat)
    return obj


def leaf(name, length, width, loc, yaw, pitch, mat):
    """Лист: сплющенный ромб-икосаэдр, вытянутый по направлению yaw/pitch."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=1, radius=1.0, location=(0, 0, 0))
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = (length / 2, width / 2, width / 8)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    # смещаем, чтобы черенок был в начале координат
    for v in obj.data.vertices:
        v.co.x += length / 2
    obj.rotation_euler = (0, -math.radians(pitch), math.radians(yaw))
    obj.location = loc
    finish(obj, mat)
    return obj


def ico(name, radius, loc, subdiv=1, mat=None, scale=(1, 1, 1)):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdiv, radius=radius, location=loc)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if mat:
        finish(obj, mat)
    return obj


def box(name, size, loc, mat=None, bevel=0.0, rot=(0, 0, 0), segments=1):
    """Коробка размером size (x, y, z) с центром в loc; rot — градусы."""
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=tuple(math.radians(a) for a in rot))
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if mat or bevel > 0:
        finish(obj, mat, bevel, segments)
    return obj


def star(name, r_outer, r_inner, depth, loc, mat, points=5):
    """Объёмная звезда: лучи в плоскости XZ, толщина по Y."""
    bm = bmesh.new()
    front, back = [], []
    for i in range(points * 2):
        a = math.pi / 2 + i * math.pi / points
        r = r_outer if i % 2 == 0 else r_inner
        x, z = r * math.cos(a), r * math.sin(a)
        front.append(bm.verts.new((x, -depth / 2, z)))
        back.append(bm.verts.new((x, depth / 2, z)))
    cf = bm.verts.new((0, -depth, 0))  # выпуклый центр спереди и сзади
    cb = bm.verts.new((0, depth, 0))
    n = len(front)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((front[j], front[i], cf))
        bm.faces.new((back[i], back[j], cb))
        bm.faces.new((front[i], front[j], back[j], back[i]))
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = loc
    finish(obj, mat)
    return obj


def on_cone(r_bottom, r_top, height, z, t, angle, out=0.0):
    """Точка на поверхности конуса: t — доля высоты (0 низ, 1 верх)."""
    r = r_bottom + (r_top - r_bottom) * t + out
    return Vector((r * math.cos(angle), r * math.sin(angle), z + height * t))


def export(path):
    """Применить модификаторы и выгрузить сцену в .glb (Y вверх)."""
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        export_apply=True,
        export_yup=True,
        export_lights=False,
        export_cameras=False,
    )


def output_path():
    """Путь .glb из аргументов: blender -b --python model.py -- out.glb"""
    argv = sys.argv
    return argv[argv.index("--") + 1] if "--" in argv else "out.glb"
