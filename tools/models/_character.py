"""Персонаж со скелетом в мультяшных пропорциях: крупная округлая голова,
плотное тело и руки, короткие ноги, заметные кисти, цельные кроссовки.

Тело — один сглаженный low-poly меш (модификатор Skin по «проволочному»
скелету из узлов), голова с лицом и причёской. Кости названы как суставы
движка (scene_core::Joint): spine, neck, shoulder_l, elbow_l, shoulder_r,
elbow_r, hip_l, knee_l, hip_r, knee_r плюс корень hips. Сторона _l — по -X,
_r — по +X, как в движке. Перед смотрит на -Y (в кадр).

Веса: каждая вершина тела достаётся участку скелета, к которому она ближе
всего (с поправкой на толщину участка), потом веса сглаживаются по сетке —
так плечи, локти и колени гнутся плавно, без разрывов.
"""

import math
import os
import sys

import bpy
from mathutils import Matrix, Vector, Quaternion

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

# Кости: (голова, хвост, родитель).
BONES = {
    "hips": ((0, 0, 0.52), (0, 0, 0.66), None),
    "spine": ((0, 0, 0.66), (0, 0, 1.12), "hips"),
    "neck": ((0, 0, 1.12), (0, 0, 1.7), "spine"),
    "shoulder_l": ((-0.25, 0, 1.05), (-0.31, 0, 0.82), "spine"),
    "elbow_l": ((-0.31, 0, 0.82), (-0.37, 0, 0.5), "shoulder_l"),
    "shoulder_r": ((0.25, 0, 1.05), (0.31, 0, 0.82), "spine"),
    "elbow_r": ((0.31, 0, 0.82), (0.37, 0, 0.5), "shoulder_r"),
    "hip_l": ((-0.11, 0, 0.52), (-0.11, 0, 0.29), "hips"),
    "knee_l": ((-0.11, 0, 0.29), (-0.11, 0, 0.0), "hip_l"),
    "hip_r": ((0.11, 0, 0.52), (0.11, 0, 0.29), "hips"),
    "knee_r": ((0.11, 0, 0.29), (0.11, 0, 0.0), "hip_r"),
}

HEAD_CENTER = (0, 0, 1.43)
HEAD_SIZE = (0.46, 0.42, 0.44)


def _nodes():
    """Узлы тела: имя → (позиция, (радиус x, радиус y)), и рёбра:
    (узел, узел, кость, зона цвета)."""
    nodes = {
        "pelvis": ((0, 0, 0.56), (0.19, 0.14)),
        "waist": ((0, 0, 0.72), (0.195, 0.145)),
        "chest": ((0, 0, 0.93), (0.225, 0.155)),
        "neck0": ((0, 0, 1.12), (0.09, 0.085)),
        "neck1": ((0, 0, 1.26), (0.085, 0.08)),
    }
    edges = [("pelvis", "waist", "hips", "torso"), ("waist", "chest", "spine", "torso"),
             ("chest", "neck0", "spine", "torso"), ("neck0", "neck1", "neck", "neck")]
    for side, sx in (("l", -1), ("r", 1)):
        nodes.update({
            f"sh_{side}": ((sx * 0.25, 0, 1.04), (0.1, 0.1)),
            f"el_{side}": ((sx * 0.31, 0, 0.82), (0.085, 0.085)),
            f"wr_{side}": ((sx * 0.355, 0, 0.62), (0.07, 0.07)),
            f"ha_{side}": ((sx * 0.37, -0.01, 0.52), (0.095, 0.08)),
            f"hip_{side}": ((sx * 0.11, 0, 0.5), (0.125, 0.125)),
            f"kn_{side}": ((sx * 0.11, 0, 0.29), (0.105, 0.105)),
            f"an_{side}": ((sx * 0.11, 0, 0.11), (0.095, 0.095)),
            f"toe_{side}": ((sx * 0.11, -0.15, 0.07), (0.1, 0.08)),
        })
        edges += [
            ("chest", f"sh_{side}", f"shoulder_{side}", "sleeve"),
            (f"sh_{side}", f"el_{side}", f"shoulder_{side}", "upper_arm"),
            (f"el_{side}", f"wr_{side}", f"elbow_{side}", "skin"),
            (f"wr_{side}", f"ha_{side}", f"elbow_{side}", "skin"),
            ("pelvis", f"hip_{side}", "hips", "pants"),
            (f"hip_{side}", f"kn_{side}", f"hip_{side}", "pants"),
            (f"kn_{side}", f"an_{side}", f"knee_{side}", "shin"),
            (f"an_{side}", f"toe_{side}", f"knee_{side}", "shoe"),
        ]
    return nodes, edges


def _nearest_edge(p, nodes, edges):
    """Ближайшее ребро с поправкой на толщину: (ребро, t вдоль ребра)."""
    best = None
    for e in edges:
        (a, ra), (b, rb) = nodes[e[0]], nodes[e[1]]
        a, b = Vector(a), Vector(b)
        ab = b - a
        t = max(0.0, min(1.0, (p - a).dot(ab) / ab.length_squared))
        r = (sum(ra) / 2) * (1 - t) + (sum(rb) / 2) * t
        score = (p - (a + ab * t)).length / r
        if best is None or score < best[0]:
            best = (score, e, t)
    return best[1], best[2]


def build(skin="#E8BE9C", shirt="#3F66C8", shirt_dark="#2C4C9E", pants="#2B3247", shoes="#E9ECF2",
          sole="#C8553D", hair="#4A3020", eyes="#1A1E29"):
    lp.reset_scene()
    m = lp.palette(skin=skin, shirt=shirt, shirt_dark=shirt_dark, pants=pants, shoes=shoes,
                   sole=sole, hair=hair, eyes=eyes, brow="#3A2618", lips="#A8574E", white="#FFFFFF",
                   cheek="#F0A59A", belt="#3A2A22")
    nodes, edges = _nodes()

    # --- Тело.
    names = list(nodes)
    mesh = bpy.data.meshes.new("body")
    mesh.from_pydata([nodes[n][0] for n in names], [(names.index(e[0]), names.index(e[1])) for e in edges], [])
    body = bpy.data.objects.new("body", mesh)
    bpy.context.collection.objects.link(body)
    bpy.context.view_layer.objects.active = body
    body.select_set(True)
    skin_mod = body.modifiers.new("skin", "SKIN")
    skin_mod.use_smooth_shade = False
    skin_mod.branch_smoothing = 0.6
    for i, n in enumerate(names):
        d = body.data.skin_vertices[0].data[i]
        d.radius = nodes[n][1]
        d.use_root = n == "pelvis"
    sub = body.modifiers.new("sub", "SUBSURF")
    sub.levels = 1
    bpy.ops.object.modifier_apply(modifier="skin")
    bpy.ops.object.modifier_apply(modifier="sub")

    # Цвет по зонам: футболка с коротким рукавом, кожа, джинсы, кроссовки
    # с белой подошвой (одна цельная деталь с ногой).
    zone_mat = {"skin": 0, "shirt": 1, "pants": 2, "shoes": 3, "sole": 4}
    for mat in (m["skin"], m["shirt"], m["pants"], m["shoes"], m["sole"]):
        body.data.materials.append(mat)
    for poly in body.data.polygons:
        poly.use_smooth = False
        c = poly.center
        e, t = _nearest_edge(c, nodes, edges)
        zone = e[3]
        if zone == "torso":
            zone = "pants" if c.z < 0.63 else "shirt"
        elif zone == "sleeve":
            zone = "shirt"
        elif zone == "upper_arm":
            zone = "shirt" if t < 0.55 else "skin"
        elif zone == "neck":
            zone = "skin"
        elif zone == "shin":
            zone = "shoes" if t > 0.8 else "pants"
        elif zone == "shoe":
            zone = "shoes"
        if zone == "shoes" and c.z < 0.045:
            zone = "sole"
        poly.material_index = zone_mat[zone]
    parts = [body]

    # Воротник и ремень — плотно к телу.
    parts.append(lp.torus("collar", 0.1, 0.022, (0, 0, 1.105), m["shirt_dark"], major_seg=14, minor_seg=5))
    belt = lp.torus("belt", 0.193, 0.016, (0, 0, 0.635), m["belt"], major_seg=16, minor_seg=4)
    belt.scale = (1, 0.74, 1)
    parts.append(belt)

    # --- Голова: крупная, скруглённая.
    hx, hy, hz = HEAD_CENTER
    w, d, h = HEAD_SIZE
    front = hy - d / 2
    parts.append(lp.box("head", HEAD_SIZE, HEAD_CENTER, m["skin"], bevel=0.14, segments=3))
    for sx in (-1, 1):
        parts.append(lp.ico(f"ear_{sx}", 0.055, (sx * (w / 2 + 0.005), 0.01, hz - 0.01), subdiv=1,
                            mat=m["skin"], scale=(0.55, 0.9, 1.15)))
        parts.append(lp.ico(f"eye_{sx}", 0.042, (sx * 0.095, front + 0.012, hz + 0.02), subdiv=2,
                            mat=m["eyes"], scale=(0.85, 0.45, 1.25)))
        parts.append(lp.ico(f"glint_{sx}", 0.013, (sx * 0.095 + 0.013, front - 0.006, hz + 0.042), subdiv=1,
                            mat=m["white"]))
        parts.append(lp.ico(f"cheek_{sx}", 0.032, (sx * 0.14, front + 0.02, hz - 0.06), subdiv=1,
                            mat=m["cheek"], scale=(1.2, 0.3, 0.7)))
        brow = lp.box(f"brow_{sx}", (0.085, 0.016, 0.022), (sx * 0.1, front + 0.004, hz + 0.105), m["brow"],
                      bevel=0.006)
        lp.rotate(brow, ry=sx * 8)
        parts.append(brow)
    parts.append(lp.ico("nose", 0.03, (0, front - 0.01, hz - 0.03), subdiv=1, mat=m["skin"], scale=(1.0, 0.8, 1.0)))
    for i, (dx, dz, r) in enumerate(((0, 0, 0), (-0.04, 0.01, -25), (0.04, 0.01, 25))):
        mouth = lp.box(f"mouth_{i}", (0.045 if i == 0 else 0.03, 0.012, 0.012), (dx, front + 0.004, hz - 0.1 + dz),
                       m["lips"])
        lp.rotate(mouth, ry=r)
        parts.append(mouth)

    # Причёска: шапка волос, затылок, виски, чёлка тремя прядями.
    parts.append(lp.box("hair_top", (w + 0.04, d + 0.04, 0.16), (0, hy + 0.01, hz + h / 2 - 0.03), m["hair"],
                        bevel=0.07, segments=3))
    parts.append(lp.box("hair_back", (w + 0.02, 0.12, 0.3), (0, hy + d / 2 - 0.03, hz + 0.06), m["hair"],
                        bevel=0.05, segments=2))
    for sx in (-1, 1):
        parts.append(lp.box(f"hair_side_{sx}", (0.05, 0.3, 0.16), (sx * (w / 2 + 0.005), hy + 0.05, hz + 0.1),
                            m["hair"], bevel=0.02))
    for i, (x, r, s) in enumerate(((-0.11, 16, 0.19), (0.02, -6, 0.2), (0.13, -18, 0.15))):
        lock = lp.box(f"fringe_{i}", (s, 0.08, 0.1), (x, front + 0.02, hz + h / 2 - 0.04), m["hair"], bevel=0.03,
                      segments=2)
        lp.rotate(lock, ry=r)
        parts.append(lock)

    # --- Скелет.
    arm_data = bpy.data.armatures.new("rig")
    rig = bpy.data.objects.new("rig", arm_data)
    bpy.context.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for name, (hd, tl, parent) in BONES.items():
        b = arm_data.edit_bones.new(name)
        b.head, b.tail = hd, tl
        b.roll = 0.0
        if parent:
            b.parent = arm_data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")

    # Веса тела — до объединения, чтобы сгладить их по сетке тела.
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = body
    body.select_set(True)
    groups = {n: body.vertex_groups.new(name=n) for n in BONES}
    for v in body.data.vertices:
        e, t = _nearest_edge(v.co, nodes, edges)
        bone = e[2]
        # Плечевой «мост» от груди к плечу: ближе к груди — корпус.
        if e[3] == "sleeve" and t < 0.5:
            bone = "spine"
        groups[bone].add([v.index], 1.0, "REPLACE")
    bpy.ops.object.mode_set(mode="WEIGHT_PAINT")
    bpy.ops.object.vertex_group_smooth(group_select_mode="ALL", factor=0.6, repeat=6)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    bpy.ops.object.mode_set(mode="OBJECT")

    # Остальные детали: голова и причёска — на neck, воротник — на spine,
    # ремень — на hips.
    for p in parts[1:]:
        bpy.context.view_layer.objects.active = p
        for mod in list(p.modifiers):
            bpy.ops.object.modifier_apply(modifier=mod.name)
        bone = {"collar": "spine", "belt": "hips"}.get(p.name, "neck")
        g = p.vertex_groups.new(name=bone)
        g.add([v.index for v in p.data.vertices], 1.0, "REPLACE")

    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    body = bpy.context.active_object
    body.name = "aleksey"
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    body.parent = rig
    mod = body.modifiers.new("rig", "ARMATURE")
    mod.object = rig
    return rig, body


def pose(rig, rotations):
    """Поза для превью: {кость: (x, y, z)} — углы в градусах в осях
    движка (X вправо, Y вверх, Z на зрителя), как scene_core::Pose."""
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="POSE")
    deltas = {}
    for name, (h, t, parent) in BONES.items():
        pb = rig.pose.bones[name]
        rest = pb.bone.matrix_local.copy()
        a_parent = deltas.get(parent, Matrix.Identity(4))
        ex, ey, ez = rotations.get(name, (0, 0, 0))
        # оси движка → оси Blender: X→X, Y→Z, Z→-Y; порядок как EulerRot::XYZ
        q = (Quaternion((1, 0, 0), math.radians(ex))
             @ Quaternion((0, 0, 1), math.radians(ey))
             @ Quaternion((0, -1, 0), math.radians(ez)))
        head = Vector(h)
        local = Matrix.Translation(head) @ q.to_matrix().to_4x4() @ Matrix.Translation(-head)
        delta = a_parent @ local
        deltas[name] = delta
        pb.matrix = delta @ rest
        bpy.context.view_layer.update()
    bpy.ops.object.mode_set(mode="OBJECT")
