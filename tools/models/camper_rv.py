"""Дом на колёсах — главная сцена всех роликов. Снаружи: ретро-кемпер
кремового цвета с бирюзовой полосой, альков над кабиной, солнечные
панели на крыше, лестница, тент над дверью. Дверь открыта, в салон можно
войти: внутри кабина с рулём и двумя креслами, стол с компьютером и
офисным креслом, уголок электроники (ESP32, паяльник, макетка), кухня,
диван, кровать в алькове.

Оси Blender: X — вдоль машины, кабина впереди (+X); дверь на стороне −Y;
Z вверх, пол салона на высоте FLOOR. Начало координат — центр на земле.
Места, куда садится персонаж (в осях Blender, высота сиденья):
  кресло у стола  (0.75, 0.30, 1.05), смотрит на +Y;
  кресло водителя (2.42, 0.55, 1.07), смотрит на +X;
  дверь (порог)   (-0.02, -1.2, 0.6), ступенька (-0.02, -1.5, 0.3).

blender -b --python tools/models/camper_rv.py -- assets/models/camper_rv.glb
"""

import math
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import lowpoly as lp
import painted as pt

T0 = time.time()
FLOOR = 0.6
ROOF = 3.05
X_REAR, X_CAB, X_FRONT = -3.7, 1.9, 3.75
HALF_W = 1.2
WALL = 0.08

PARTS = []


def log(msg):
    print(f"[{time.time() - T0:6.1f}s] {msg}", flush=True)


def B(name, size, loc, kind, color, rot=(0, 0, 0), bevel=0.012, **kw):
    o = lp.box(name, size, loc, rot=rot, bevel=bevel)
    PARTS.append(pt.tag(o, kind, color, **kw))
    return o


def CYL(name, r, h, z, kind, color, x=0.0, y=0.0, verts=10, rot=None, r_top=None, **kw):
    o = lp.cylinder(name, r, h, z, verts=verts, x=x, y=y, r_top=r_top)
    if rot:
        lp.rotate(o, *rot)
    PARTS.append(pt.tag(o, kind, color, **kw))
    return o


def cut(obj, holes):
    """Вырезать в объекте прямоугольные проёмы: [(центр, размер)]."""
    for i, (c, s) in enumerate(holes):
        cutter = lp.box(f"{obj.name}_cut{i}", s, c)
        m = obj.modifiers.new(f"hole{i}", "BOOLEAN")
        m.operation = "DIFFERENCE"
        m.solver = "EXACT"
        m.object = cutter
        cutter.hide_render = True
        cutter.hide_viewport = True
    bpy.context.view_layer.objects.active = obj
    for m in list(obj.modifiers):
        bpy.ops.object.modifier_apply(modifier=m.name)
    for i in range(len(holes)):
        bpy.data.objects.remove(bpy.data.objects[f"{obj.name}_cut{i}"])
    return obj


def wall(name, size, loc, holes, out_kind, out_color, in_color, inward, lining=0.025):
    """Стена: снаружи краска, внутри деревянная обшивка; проёмы насквозь.
    inward — ось и знак внутрь салона, например ("y", +1)."""
    w = lp.box(name, size, loc)
    cut(w, [(c, tuple(s + (0.3 if i == "xyz".index(inward[0]) else 0) for i, s in enumerate(sz)))
            for c, sz in holes])
    PARTS.append(pt.tag(w, out_kind, out_color))
    ax = "xyz".index(inward[0])
    lsize = list(size)
    lsize[ax] = lining
    lloc = list(loc)
    lloc[ax] += inward[1] * (size[ax] / 2 + lining / 2)
    l = lp.box(name + "_in", tuple(lsize), tuple(lloc))
    cut(l, [(c, tuple(s + (0.3 if i == ax else 0) for i, s in enumerate(sz))) for c, sz in holes])
    PARTS.append(pt.tag(l, "wood_v" if ax != 2 else "wood", in_color))
    return w


def glass(name, size, loc, rot=(0, 0, 0), color="#5E8FA8", alpha=0.3):
    o = lp.box(name, size, loc, rot=rot)
    PARTS.append(pt.tag(o, "glass", color, alpha=alpha))
    return o


def frame(name, center, size, axis, color="#E9E2D2"):
    """Рамка окна вокруг проёма (4 бруска)."""
    cx, cy, cz = center
    w, h = (size[0], size[2]) if axis == "y" else (size[1], size[2])
    t = 0.05
    for i, (du, dz, sw, sh) in enumerate([(0, h / 2, w + 2 * t, t), (0, -h / 2, w + 2 * t, t),
                                          (w / 2, 0, t, h), (-w / 2, 0, t, h)]):
        if axis == "y":
            B(f"{name}_f{i}", (sw, 0.14, sh), (cx + du, cy, cz + dz), "paint", color, bevel=0.008)
        else:
            B(f"{name}_f{i}", (0.14, sw, sh), (cx, cy + du, cz + dz), "paint", color, bevel=0.008)


# ---------------------------------------------------------------- снаружи

CREAM, TEAL, ORANGE, DARK = "#F3E9D2", "#2E9AA0", "#F08A3C", "#2E3238"
PANEL = "#E6D3B0"


def body():
    zc = (FLOOR - 0.15 + ROOF) / 2
    h = ROOF - (FLOOR - 0.15)
    length = X_CAB - X_REAR
    xc = (X_CAB + X_REAR) / 2
    side_minus = [((1.3, -HALF_W, 1.95), (0.85, WALL, 0.7)),        # окно над верстаком
                  ((-2.25, -HALF_W, 1.95), (1.2, WALL, 0.7)),       # окно кухни
                  ((-0.02, -HALF_W, 1.6), (0.78, WALL, 2.0))]       # дверь
    side_plus = [((0.75, HALF_W, 2.0), (1.3, WALL, 0.75)),          # окно над столом
                 ((-2.35, HALF_W, 1.9), (1.7, WALL, 0.8))]          # окно у дивана
    wall("wall_minus", (length, WALL, h), (xc, -HALF_W, zc), side_minus, "paint", CREAM, PANEL, ("y", 1))
    wall("wall_plus", (length, WALL, h), (xc, HALF_W, zc), side_plus, "paint", CREAM, PANEL, ("y", -1))
    wall("wall_rear", (WALL, 2 * HALF_W + WALL, h), (X_REAR, 0, zc), [((X_REAR, 0, 1.95), (WALL, 1.0, 0.7))],
         "paint", CREAM, PANEL, ("x", 1))
    # крыша и потолок с люком
    wall("roof", (length + 0.1, 2 * HALF_W + 0.1, 0.1), (xc, 0, ROOF), [((-1.0, 0, ROOF), (0.8, 0.8, 0.1))],
         "paint", "#ECE4D4", "#EFE3CC", ("z", -1))
    glass("skylight", (0.86, 0.86, 0.04), (-1.0, 0, ROOF + 0.07), color="#9FD3E0", alpha=0.35)
    B("skylight_frame", (0.95, 0.95, 0.06), (-1.0, 0, ROOF + 0.03), "paint", "#DDD5C5")
    # пол
    fl = lp.box("floor", (X_FRONT - 0.3 - X_REAR, 2 * HALF_W - 0.05, 0.12), ((X_FRONT - 0.3 + X_REAR) / 2, 0,
                                                                              FLOOR - 0.06))
    PARTS.append(pt.tag(fl, "wood", "#B98A5A"))
    # низ кузова
    B("skirt", (X_FRONT - 0.1 - X_REAR, 2 * HALF_W + 0.04, 0.32), ((X_FRONT - 0.1 + X_REAR) / 2, 0, FLOOR - 0.28),
      "paint", "#4A4E55", bevel=0.03)
    # полосы
    for y in (-HALF_W - 0.045, HALF_W + 0.045):
        B(f"stripe_t{y}", (length + 0.02, 0.02, 0.22), (xc, y, 1.15), "paint", TEAL, bevel=0.004)
        B(f"stripe_o{y}", (length + 0.02, 0.02, 0.06), (xc, y, 1.32), "paint", ORANGE, bevel=0.004)
    B("stripe_rear_t", (0.02, 2 * HALF_W, 0.22), (X_REAR - 0.045, 0, 1.15), "paint", TEAL, bevel=0.004)
    B("stripe_rear_o", (0.02, 2 * HALF_W, 0.06), (X_REAR - 0.045, 0, 1.32), "paint", ORANGE, bevel=0.004)
    for name, c, s in [("win_m1", (1.3, -HALF_W, 1.95), (0.85, 0, 0.7)), ("win_m2", (-2.25, -HALF_W, 1.95), (1.2, 0, 0.7)),
                       ("win_p1", (0.75, HALF_W, 2.0), (1.3, 0, 0.75)), ("win_p2", (-2.35, HALF_W, 1.9), (1.7, 0, 0.8))]:
        frame(name, c, s, "y")
        glass(name + "_g", (s[0], 0.02, s[2]), c)
    frame("win_rear", (X_REAR, 0, 1.95), (0, 1.0, 0.7), "x")
    glass("win_rear_g", (0.02, 1.0, 0.7), (X_REAR, 0, 1.95))


def cab():
    zc = (FLOOR - 0.15 + 2.35) / 2
    h = 2.35 - (FLOOR - 0.15)
    ln = 3.08 - X_CAB
    xc = (3.08 + X_CAB) / 2
    for s in (-1, 1):
        wall(f"cab_side{s}", (ln, WALL, h), (xc, s * HALF_W, zc), [((2.6, s * HALF_W, 1.85), (0.8, WALL, 0.65))],
             "paint", CREAM, "#5A5F66", ("y", -s))
        frame(f"cab_win{s}", (2.6, s * HALF_W, 1.85), (0.8, 0, 0.65), "y")
        glass(f"cab_win{s}_g", (0.8, 0.02, 0.65), (2.6, s * HALF_W, 1.85))
        B(f"cab_stripe_t{s}", (ln + 0.6, 0.02, 0.22), (xc + 0.3, s * (HALF_W + 0.045), 1.15), "paint", TEAL, bevel=0.004)
        B(f"cab_stripe_o{s}", (ln + 0.6, 0.02, 0.06), (xc + 0.3, s * (HALF_W + 0.045), 1.32), "paint", ORANGE,
          bevel=0.004)
        # зеркала
        B(f"mirror_arm{s}", (0.06, 0.3, 0.05), (3.0, s * (HALF_W + 0.15), 1.75), "metal", DARK)
        B(f"mirror{s}", (0.06, 0.16, 0.3), (3.0, s * (HALF_W + 0.32), 1.75), "metal", DARK, bevel=0.02)
    # капот и бампер
    B("hood", (X_FRONT - 3.05, 2 * HALF_W + 0.04, 0.85), ((X_FRONT + 3.05) / 2, 0, FLOOR + 0.2), "paint", CREAM, bevel=0.08)
    B("hood_top", (0.4, 2 * HALF_W, 0.3), (3.2, 0, FLOOR + 0.62), "paint", CREAM, bevel=0.06)
    B("grille", (0.04, 1.1, 0.32), (X_FRONT + 0.005, 0, FLOOR + 0.15), "metal", "#9AA0A8", bevel=0.01)
    B("bumper", (0.18, 2 * HALF_W + 0.1, 0.18), (X_FRONT + 0.05, 0, FLOOR - 0.25), "metal", "#B8BEC6", bevel=0.04)
    for s in (-1, 1):
        hl = CYL(f"headlight{s}", 0.13, 0.06, 0, "glow", "#FFF3C8", rot=(0, 90, 0), emission="#FFE7A8", strength=1.5)
        hl.location = (X_FRONT + 0.02, s * 0.82, FLOOR + 0.18)
    # лобовое стекло и рамка
    dx, dz = 3.08 - 2.75, 2.35 - (FLOOR + 0.75)
    ang = math.degrees(math.atan2(dx, dz))
    glass("windshield", (0.02, 2 * HALF_W - 0.14, math.hypot(dx, dz)), ((3.08 + 2.75) / 2 + 0.06, 0, (2.35 + FLOOR + 0.75) / 2),
          rot=(0, -ang, 0), alpha=0.22)
    for s in (-1, 1):
        B(f"pillar{s}", (0.08, 0.08, math.hypot(dx, dz) + 0.05), ((3.08 + 2.75) / 2 + 0.06, s * (HALF_W - 0.04),
                                                                  (2.35 + FLOOR + 0.75) / 2), "paint", CREAM,
          rot=(0, -ang, 0))
    B("dash_top_lip", (0.2, 2 * HALF_W, 0.06), (3.12, 0, FLOOR + 0.76), "paint", CREAM)
    # альков над кабиной
    B("alcove", (3.3 - X_CAB, 2 * HALF_W + WALL, ROOF - 2.35 + 0.05), ((3.3 + X_CAB) / 2, 0, (ROOF + 2.35) / 2),
      "paint", CREAM, bevel=0.18)
    B("alcove_win", (0.03, 1.2, 0.22), (3.3 + 0.0, 0, 2.75), "glass", "#5E8FA8", alpha=0.6)
    for s in (-1, 1):
        B(f"alcove_stripe{s}", (3.3 - X_CAB - 0.1, 0.02, 0.06), ((3.3 + X_CAB) / 2, s * (HALF_W + 0.045), 2.55),
          "paint", ORANGE, bevel=0.004)


def wheels():
    for x in (-2.45, -1.6, 2.75):
        for s in (-1, 1):
            t = lp.cylinder(f"tire{x}{s}", 0.4, 0.28, 0, verts=16)
            lp.rotate(t, 90, 0, 0)
            t.location = (x, s * (HALF_W - 0.1), 0.4)
            PARTS.append(pt.tag(t, "rubber", "#2A2B2F"))
            hub = lp.cylinder(f"hub{x}{s}", 0.2, 0.3, 0, verts=12)
            lp.rotate(hub, 90, 0, 0)
            hub.location = (x, s * (HALF_W - 0.09), 0.4)
            PARTS.append(pt.tag(hub, "metal", "#C9CED6"))
        # арки
        for s in (-1, 1):
            B(f"arch{x}{s}", (1.0, 0.1, 0.12), (x, s * (HALF_W + 0.02), 0.86), "paint", "#4A4E55", bevel=0.04)


def roof_stuff():
    # солнечные панели
    for i, x in enumerate((-2.9, -1.95, 0.0, 0.95)):
        if abs(x + 1.0) < 0.6:
            continue
        cx, cy, cz = x, 0.15, ROOF + 0.2
        B(f"solar_frame{i}", (0.9, 1.7, 0.05), (cx, cy, cz), "metal", "#C3C8CF", rot=(8, 0, 0), bevel=0.01)
        for a in range(2):
            for b in range(4):
                B(f"solar_cell{i}_{a}{b}", (0.4, 0.38, 0.02), (cx - 0.21 + a * 0.42, cy - 0.6 + b * 0.4, cz + 0.035),
                  "metal", "#23407A", rot=(8, 0, 0), bevel=0.0)
        for s in (-1, 1):
            B(f"solar_leg{i}{s}", (0.05, 0.05, 0.22), (cx, cy + s * 0.75, ROOF + 0.11), "metal", "#8A9098")
    B("ac_unit", (0.75, 0.6, 0.3), (1.25, -0.5, ROOF + 0.2), "paint", "#E9E9E6", bevel=0.05)
    B("vent", (0.4, 0.4, 0.12), (-3.2, -0.7, ROOF + 0.1), "paint", "#E9E9E6", bevel=0.03)
    # лестница сзади
    for s in (-1, 1):
        B(f"ladder_rail{s}", (0.04, 0.04, 2.5), (X_REAR - 0.12, 0.55 + s * 0.2, 1.85), "metal", "#AEB4BC")
    for i in range(8):
        B(f"ladder_step{i}", (0.035, 0.4, 0.035), (X_REAR - 0.12, 0.55, 0.85 + i * 0.3), "metal", "#AEB4BC")
    B("roof_rail", (0.04, 0.04, 0.3), (X_REAR + 0.1, 0.55, ROOF + 0.12), "metal", "#AEB4BC")
    # фонари сзади, запаска
    for s in (-1, 1):
        B(f"taillight{s}", (0.04, 0.16, 0.3), (X_REAR - 0.05, s * 0.98, 0.85), "glow", "#C82A2A",
          emission="#FF2A1A", strength=1.0)
    sp = CYL("spare", 0.36, 0.22, 0, "rubber", "#2A2B2F", verts=16, rot=(0, 90, 0))
    sp.location = (X_REAR - 0.2, -0.45, 1.9)
    sc = CYL("spare_cover", 0.3, 0.24, 0, "paint", TEAL, verts=16, rot=(0, 90, 0))
    sc.location = (X_REAR - 0.21, -0.45, 1.9)


def door_and_awning():
    # открытая дверь (петли у переднего края проёма)
    hinge = (0.37, -HALF_W - 0.04)
    d = B("door", (0.76, 0.05, 1.98), (hinge[0] - 0.38, hinge[1], 1.6), "paint", CREAM, bevel=0.02)
    lp.rotate(d, 0, 0, 105, pivot=(hinge[0], hinge[1], 0))
    win = B("door_win", (0.42, 0.06, 0.5), (hinge[0] - 0.38, hinge[1], 2.15), "glass", "#5E8FA8", alpha=0.35)
    lp.rotate(win, 0, 0, 105, pivot=(hinge[0], hinge[1], 0))
    st = B("door_stripe", (0.76, 0.02, 0.22), (hinge[0] - 0.38, hinge[1] - 0.03, 1.15), "paint", TEAL, bevel=0.004)
    lp.rotate(st, 0, 0, 105, pivot=(hinge[0], hinge[1], 0))
    knob = B("door_knob", (0.05, 0.08, 0.05), (hinge[0] - 0.68, hinge[1] - 0.05, 1.55), "metal", "#C9A64A")
    lp.rotate(knob, 0, 0, 105, pivot=(hinge[0], hinge[1], 0))
    # ступенька
    B("step", (0.8, 0.42, 0.06), (-0.02, -HALF_W - 0.25, 0.3), "metal", "#8A9098", bevel=0.01)
    for s in (-1, 1):
        B(f"step_arm{s}", (0.04, 0.4, 0.04), (-0.02 + s * 0.36, -HALF_W - 0.1, 0.42), "metal", "#8A9098", rot=(-35, 0, 0))
    # фонарь над дверью
    B("porch_light", (0.16, 0.1, 0.12), (-0.02, -HALF_W - 0.08, 2.78), "glow", "#FFE0A0", emission="#FFC060", strength=6)
    # тент в полоску
    x0, x1 = -3.4, 1.0
    B("awning_roll", (x1 - x0 + 0.2, 0.2, 0.2), ((x0 + x1) / 2, -HALF_W - 0.12, 2.92), "paint", "#E2E2E2", bevel=0.06)
    n = 11
    width = (x1 - x0) / n
    depth = 2.35
    drop = 0.32
    ang = math.degrees(math.atan2(drop, depth))
    for i in range(n):
        x = x0 + (i + 0.5) * width
        o = B(f"awning{i}", (width + 0.005, depth, 0.025), (x, -HALF_W - 0.12 - depth / 2, 2.88 - drop / 2),
              "fabric", ORANGE if i % 2 == 0 else "#F6EBD6", bevel=0.0)
        lp.rotate(o, -ang, 0, 0)
        val = B(f"valance{i}", (width + 0.005, 0.02, 0.14), (x, -HALF_W - 0.12 - depth, 2.88 - drop - 0.07),
                "fabric", ORANGE if i % 2 == 0 else "#F6EBD6", bevel=0.0)
    for x in (x0 + 0.05, x1 - 0.05):
        B(f"awning_pole{x}", (0.04, 0.04, 2.56), (x, -HALF_W - 0.12 - depth, 1.28), "metal", "#AEB4BC")


# ---------------------------------------------------------------- внутри

def cab_inside():
    # кресла водителя и пассажира
    for name, y in (("driver", 0.55), ("passenger", -0.55)):
        x = 2.42
        CYL(f"{name}_base", 0.16, 0.24, FLOOR, "metal", "#3A3E44", x=x, y=y)
        B(f"{name}_seat", (0.55, 0.52, 0.2), (x, y, FLOOR + 0.37), "fabric", "#6B4F3A", bevel=0.05)
        b = B(f"{name}_back", (0.16, 0.52, 0.72), (x - 0.3, y, FLOOR + 0.82), "fabric", "#6B4F3A", bevel=0.05)
        lp.rotate(b, 0, -10, 0)
        B(f"{name}_head", (0.12, 0.3, 0.2), (x - 0.37, y, FLOOR + 1.3), "fabric", "#5A4030", bevel=0.04)
        for s in (-1, 1):
            B(f"{name}_arm{s}", (0.38, 0.06, 0.06), (x - 0.05, y + s * 0.3, FLOOR + 0.62), "fabric", "#5A4030", bevel=0.02)
    # приборная панель
    B("dash", (0.45, 2 * HALF_W - 0.1, 0.55), (3.05, 0, FLOOR + 0.5), "plain", "#3A3D44", bevel=0.05)
    B("dash_top", (0.35, 2 * HALF_W - 0.1, 0.06), (3.0, 0, FLOOR + 0.79), "plain", "#2E3036", bevel=0.02)
    for i, dy in enumerate((-0.1, 0.1)):
        gg = CYL(f"gauge{i}", 0.07, 0.02, 0, "glow", "#9FE8FF", rot=(0, 70, 0), emission="#6FD8FF", strength=2.0)
        gg.location = (2.84, 0.55 + dy, FLOOR + 0.72)
    # руль
    col = CYL("steer_column", 0.04, 0.45, 0, "metal", "#2E3036", verts=8, rot=(0, -60, 0))
    col.location = (2.95, 0.55, FLOOR + 0.62)
    w = lp.torus("steering_wheel", 0.2, 0.025, (0, 0, 0), major_seg=20, minor_seg=6)
    lp.rotate(w, 0, -60, 0)
    w.location = (2.78, 0.55, FLOOR + 0.75)
    PARTS.append(pt.tag(w, "rubber", "#2A2B2F"))
    sp = B("steer_spoke", (0.03, 0.38, 0.04), (2.78, 0.55, FLOOR + 0.75), "metal", "#5A5E66", rot=(0, -60, 0))
    B("gear", (0.04, 0.04, 0.3), (2.85, 0.0, FLOOR + 0.25), "metal", "#2E3036", rot=(0, -20, 0))
    B("gear_knob", (0.08, 0.08, 0.08), (2.8, 0.0, FLOOR + 0.42), "plain", "#2A2B2F", bevel=0.03)
    B("cab_floor_mat", (1.0, 2.2, 0.02), (2.55, 0, FLOOR + 0.01), "fabric", "#3A3D44", bevel=0.0)
    # маленькая фигурка-кактус на панели и карта
    CYL("dash_cactus_pot", 0.05, 0.07, FLOOR + 0.82, "paint", ORANGE, x=3.0, y=-0.6, verts=8)
    CYL("dash_cactus", 0.03, 0.12, FLOOR + 0.89, "foliage", "#4E9A44", x=3.0, y=-0.6, verts=6)
    # кровать в алькове
    B("alcove_floor", (1.35, 2 * HALF_W - 0.05, 0.08), (X_CAB + 0.55, 0, 2.38), "wood", "#B98A5A")
    B("mattress", (1.25, 2 * HALF_W - 0.15, 0.16), (X_CAB + 0.6, 0, 2.5), "fabric", "#F4F0E6", bevel=0.05)
    B("blanket", (0.95, 2 * HALF_W - 0.12, 0.06), (X_CAB + 0.72, 0, 2.6), "fabric", "#3E7FB0", bevel=0.03)
    for y in (-0.5, 0.5):
        B(f"pillow{y}", (0.32, 0.5, 0.13), (X_CAB + 0.25, y, 2.64), "fabric", "#F7E6C8", bevel=0.05)
    B("alcove_lip", (0.06, 2 * HALF_W - 0.05, 0.25), (X_CAB + 0.02, 0, 2.32), "wood", "#9E7448")


def desk_corner():
    # стол у стены +Y
    B("desk_top", (1.45, 0.62, 0.05), (0.75, HALF_W - 0.35, FLOOR + 0.75), "wood", "#C79A66", bevel=0.01)
    for x in (0.08, 1.42):
        B(f"desk_leg{x}", (0.05, 0.56, 0.73), (x, HALF_W - 0.35, FLOOR + 0.365), "wood", "#9E7448")
    B("pc_tower", (0.22, 0.44, 0.48), (1.25, HALF_W - 0.33, FLOOR + 0.25), "plain", "#25272D", bevel=0.02)
    B("pc_glow", (0.005, 0.3, 0.02), (1.14, HALF_W - 0.33, FLOOR + 0.42), "glow", "#7FE0FF", emission="#40C8FF",
      strength=5)
    # монитор с «кодом»
    B("monitor_stand", (0.18, 0.12, 0.02), (0.75, HALF_W - 0.18, FLOOR + 0.785), "metal", "#2A2C32")
    B("monitor_neck", (0.04, 0.04, 0.25), (0.75, HALF_W - 0.15, FLOOR + 0.9), "metal", "#2A2C32")
    B("monitor", (0.78, 0.05, 0.46), (0.75, HALF_W - 0.14, FLOOR + 1.2), "plain", "#1E2026", bevel=0.015)
    B("screen", (0.72, 0.01, 0.4), (0.75, HALF_W - 0.17, FLOOR + 1.2), "glow", "#1B2A3A", emission="#2A6A9A",
      strength=1.6)
    for i in range(9):
        w = 0.18 + (i * 37 % 5) * 0.08
        col = ["#7FE0A0", "#FFC46A", "#9FD0FF", "#FF8FB0"][i % 4]
        B(f"code{i}", (w, 0.005, 0.018), (0.45 + w / 2 + (i % 3) * 0.04, HALF_W - 0.177, FLOOR + 1.36 - i * 0.035),
          "glow", col, emission=col, strength=3.0, bevel=0.0)
    B("keyboard", (0.44, 0.15, 0.025), (0.72, HALF_W - 0.5, FLOOR + 0.79), "plain", "#2E3036", bevel=0.008)
    B("mouse", (0.06, 0.1, 0.03), (1.05, HALF_W - 0.5, FLOOR + 0.79), "plain", "#2E3036", bevel=0.012)
    CYL("desk_mug", 0.045, 0.1, FLOOR + 0.775, "paint", "#E25A3A", x=0.22, y=HALF_W - 0.45, verts=10)
    CYL("desk_plant_pot", 0.07, 0.11, FLOOR + 0.775, "paint", "#E9E2D2", x=1.32, y=HALF_W - 0.15, verts=10)
    for i in range(5):
        lf = lp.ico(f"desk_leaf{i}", 0.07, (1.32 + math.cos(i * 1.3) * 0.06, HALF_W - 0.15 + math.sin(i * 1.3) * 0.06,
                                            FLOOR + 0.93 + (i % 2) * 0.05), subdiv=1, scale=(1, 0.6, 0.9))
        PARTS.append(pt.tag(lf, "foliage", "#4E9A44"))
    # лампа на кронштейне
    B("lamp_arm", (0.03, 0.03, 0.4), (0.12, HALF_W - 0.1, FLOOR + 0.98), "metal", "#2A2C32")
    B("lamp_arm2", (0.3, 0.03, 0.03), (0.25, HALF_W - 0.1, FLOOR + 1.18), "metal", "#2A2C32")
    lamp = lp.cone("desk_lamp_shade", 0.09, 0.04, 0.12, 0, verts=10)
    lamp.location = (0.4, HALF_W - 0.1, FLOOR + 1.12)
    PARTS.append(pt.tag(lamp, "paint", "#2E9AA0"))
    B("desk_lamp_bulb", (0.07, 0.07, 0.02), (0.4, HALF_W - 0.1, FLOOR + 1.06), "glow", "#FFE7B0",
      emission="#FFD080", strength=8)
    # стикеры на стене
    for i, c in enumerate(["#FFE35A", "#FF8FB0", "#9FE0A0", "#9FD0FF"]):
        B(f"sticky{i}", (0.09, 0.005, 0.09), (-0.12 + (i % 2) * 0.04, HALF_W - 0.035, FLOOR + 1.15 + i * 0.13),
          "paint", c, bevel=0.0)
    # офисное кресло (смотрит на стол, +Y)
    cx, cy = 0.75, 0.3
    CYL("chair_base", 0.04, 0.32, FLOOR + 0.06, "metal", "#2A2C32", x=cx, y=cy, verts=8)
    for i in range(5):
        a = i / 5 * 6.28
        B(f"chair_foot{i}", (0.3, 0.04, 0.03), (cx + math.cos(a) * 0.15, cy + math.sin(a) * 0.15, FLOOR + 0.05),
          "metal", "#2A2C32", rot=(0, 0, math.degrees(a)))
        CYL(f"chair_wheel{i}", 0.03, 0.03, FLOOR, "rubber", "#1E1F23", x=cx + math.cos(a) * 0.29,
            y=cy + math.sin(a) * 0.29, verts=6)
    B("chair_seat", (0.5, 0.48, 0.08), (cx, cy, FLOOR + 0.41), "fabric", "#2E3A52", bevel=0.03)
    b = B("chair_back", (0.46, 0.07, 0.55), (cx, cy - 0.27, FLOOR + 0.76), "fabric", "#2E3A52", bevel=0.04)
    lp.rotate(b, 8, 0, 0)
    for s in (-1, 1):
        B(f"chair_arm{s}", (0.05, 0.3, 0.04), (cx + s * 0.27, cy - 0.02, FLOOR + 0.62), "plain", "#2A2C32")
        B(f"chair_armpost{s}", (0.04, 0.04, 0.18), (cx + s * 0.27, cy - 0.08, FLOOR + 0.52), "plain", "#2A2C32")


def esp32_corner():
    y0 = -HALF_W + 0.3
    B("bench_top", (1.0, 0.55, 0.05), (1.38, y0, FLOOR + 0.78), "wood", "#C79A66", bevel=0.01)
    B("bench_cab", (1.0, 0.5, 0.74), (1.38, y0 + 0.01, FLOOR + 0.37), "wood_v", "#A97E52", bevel=0.01)
    for i in range(2):
        B(f"bench_drawer{i}", (0.42, 0.02, 0.28), (1.15 + i * 0.46, y0 + 0.27, FLOOR + 0.45), "wood_v", "#C79A66")
        B(f"bench_handle{i}", (0.12, 0.03, 0.02), (1.15 + i * 0.46, y0 + 0.29, FLOOR + 0.55), "metal", "#C9A64A")
    top = FLOOR + 0.805
    # плата ESP32: тёмный текстолит, серебристый модуль, золотые ножки, светодиод
    B("esp32_pcb", (0.055, 0.12, 0.006), (1.2, y0 + 0.05, top + 0.003), "plain", "#1E2A38", bevel=0.0)
    B("esp32_module", (0.04, 0.05, 0.006), (1.2, y0 + 0.08, top + 0.009), "metal", "#C9CED6", bevel=0.0)
    B("esp32_antenna", (0.04, 0.015, 0.004), (1.2, y0 + 0.103, top + 0.008), "plain", "#2A3A4A", bevel=0.0)
    for s in (-1, 1):
        B(f"esp32_pins{s}", (0.005, 0.11, 0.004), (1.2 + s * 0.024, y0 + 0.05, top + 0.008), "metal", "#D8B04A", bevel=0.0)
    B("esp32_usb", (0.012, 0.012, 0.006), (1.2, y0 - 0.008, top + 0.008), "metal", "#AEB4BC", bevel=0.0)
    B("esp32_led", (0.005, 0.005, 0.004), (1.21, y0 + 0.0, top + 0.009), "glow", "#FF4040", emission="#FF2020",
      strength=10, bevel=0.0)
    B("esp32_led2", (0.005, 0.005, 0.004), (1.19, y0 + 0.0, top + 0.009), "glow", "#40A0FF", emission="#2080FF",
      strength=10, bevel=0.0)
    # макетная плата с проводами
    B("breadboard", (0.17, 0.055, 0.01), (1.38, y0 + 0.06, top + 0.005), "plain", "#F2F0EA", bevel=0.002)
    for i, c in enumerate(["#E2453A", "#3A7FE2", "#F2C23A", "#3AB86A", "#E2453A"]):
        w = lp.torus(f"wire{i}", 0.04 + i * 0.008, 0.002, (0, 0, 0), major_seg=10, minor_seg=3)
        lp.rotate(w, 90, 0, 0)
        w.location = (1.3 + i * 0.03, y0 + 0.06, top + 0.012)
        PARTS.append(pt.tag(w, "plain", c))
    # паяльная станция и паяльник
    B("solder_station", (0.16, 0.12, 0.09), (1.68, y0 + 0.1, top + 0.045), "plain", "#2E3036", bevel=0.01)
    B("solder_display", (0.06, 0.005, 0.03), (1.68, y0 + 0.04, top + 0.06), "glow", "#FF7A3A", emission="#FF6020",
      strength=6, bevel=0.0)
    B("solder_stand", (0.03, 0.03, 0.08), (1.7, y0 - 0.06, top + 0.04), "metal", "#AEB4BC")
    coil = lp.torus("solder_coil", 0.025, 0.004, (0, 0, 0), major_seg=10, minor_seg=3)
    lp.rotate(coil, 0, 60, 0)
    coil.location = (1.68, y0 - 0.06, top + 0.1)
    PARTS.append(pt.tag(coil, "metal", "#C9CED6"))
    iron = CYL("solder_iron", 0.013, 0.2, 0, "plain", "#2E9AA0", verts=8, rot=(0, 60, 0))
    iron.location = (1.62, y0 - 0.06, top + 0.12)
    tip = CYL("solder_tip", 0.005, 0.07, 0, "metal", "#B8BEC6", verts=6, rot=(0, 60, 0))
    tip.location = (1.71, y0 - 0.06, top + 0.07)
    B("solder_cable", (0.006, 0.006, 0.15), (1.6, y0 + 0.02, top + 0.09), "rubber", "#1E1F23", rot=(40, 0, 0))
    B("sponge", (0.05, 0.05, 0.012), (1.76, y0 - 0.06, top + 0.006), "fabric", "#F2D23A")
    CYL("solder_spool", 0.035, 0.025, top, "metal", "#C9CED6", x=1.82, y=y0 + 0.1, verts=10)
    # мультиметр
    B("multimeter", (0.09, 0.16, 0.035), (1.0, y0 + 0.05, top + 0.018), "plain", "#F2C23A", bevel=0.01)
    B("multimeter_lcd", (0.06, 0.04, 0.003), (1.0, y0 + 0.08, top + 0.036), "glow", "#C8E8B0",
      emission="#A0C890", strength=1.0, bevel=0.0)
    # коробка с деталями и лупа с подсветкой
    B("parts_box", (0.2, 0.12, 0.06), (1.05, y0 - 0.15, top + 0.03), "plain", "#7FB8D8", bevel=0.01)
    B("magnifier_arm", (0.02, 0.02, 0.38), (1.82, y0 - 0.18, top + 0.19), "metal", "#2A2C32")
    lens = lp.torus("magnifier", 0.07, 0.012, (0, 0, 0), major_seg=14, minor_seg=4)
    lp.rotate(lens, 50, 0, 0)
    lens.location = (1.68, y0 - 0.1, top + 0.36)
    PARTS.append(pt.tag(lens, "glow", "#E8F6FF", emission="#C8E8FF", strength=4))
    # перфопанель с инструментами
    B("pegboard", (0.62, 0.02, 0.42), (1.05, -HALF_W + 0.035, FLOOR + 1.12), "wood_v", "#D8B888", bevel=0.005)
    for i, (c, h) in enumerate([("#E2453A", 0.2), ("#3A7FE2", 0.17), ("#F2C23A", 0.15), ("#2E3036", 0.22)]):
        B(f"tool{i}", (0.03, 0.02, h), (0.83 + i * 0.13, -HALF_W + 0.055, FLOOR + 1.15), "plain", c, bevel=0.008)
    B("wire_roll", (0.1, 0.03, 0.1), (1.27, -HALF_W + 0.06, FLOOR + 1.2), "plain", "#E2453A", bevel=0.03)


def living():
    # кухня у стены −Y сзади
    B("kitchen_cab", (1.5, 0.58, 0.85), (-2.25, -HALF_W + 0.33, FLOOR + 0.425), "wood_v", "#5E9E9A", bevel=0.01)
    B("kitchen_top", (1.55, 0.62, 0.05), (-2.25, -HALF_W + 0.35, FLOOR + 0.875), "wood", "#E0C49A", bevel=0.01)
    B("sink", (0.4, 0.34, 0.02), (-2.6, -HALF_W + 0.35, FLOOR + 0.9), "metal", "#B8BEC6", bevel=0.01)
    B("tap", (0.03, 0.03, 0.22), (-2.6, -HALF_W + 0.12, FLOOR + 1.0), "metal", "#B8BEC6")
    for i in range(2):
        CYL(f"burner{i}", 0.08, 0.015, FLOOR + 0.9, "metal", "#2E3036", x=-1.95 + i * 0.25, y=-HALF_W + 0.35, verts=10)
    CYL("kettle", 0.08, 0.15, FLOOR + 0.92, "paint", "#E25A3A", x=-1.95, y=-HALF_W + 0.35, verts=10)
    for i in range(3):
        B(f"kdoor{i}", (0.46, 0.02, 0.7), (-2.75 + i * 0.5, -HALF_W + 0.63, FLOOR + 0.42), "wood_v", "#6FB0AA")
    # верхние шкафчики с обеих сторон
    for s in (-1, 1):
        B(f"upper_cab{s}", (2.2, 0.36, 0.42), (-2.45, s * (HALF_W - 0.22), 2.7), "wood_v", "#5E9E9A", bevel=0.01)
        for i in range(4):
            B(f"upper_door{s}{i}", (0.5, 0.02, 0.36), (-3.27 + i * 0.55, s * (HALF_W - 0.41), 2.7), "wood_v", "#6FB0AA")
    # диван у стены +Y сзади
    B("sofa_base", (1.9, 0.6, 0.42), (-2.45, HALF_W - 0.34, FLOOR + 0.21), "wood_v", "#A97E52", bevel=0.01)
    B("sofa_seat", (1.9, 0.58, 0.14), (-2.45, HALF_W - 0.34, FLOOR + 0.49), "fabric", "#D9643A", bevel=0.05)
    B("sofa_back", (1.9, 0.14, 0.5), (-2.45, HALF_W - 0.08, FLOOR + 0.8), "fabric", "#D9643A", bevel=0.05)
    for i, c in enumerate(["#F2D23A", "#2E9AA0", "#F7E6C8"]):
        p = B(f"cushion{i}", (0.36, 0.14, 0.3), (-3.1 + i * 0.6, HALF_W - 0.25, FLOOR + 0.72), "fabric", c, bevel=0.05)
        lp.rotate(p, -15, 0, 0)
    B("blanket_sofa", (0.6, 0.6, 0.03), (-1.8, HALF_W - 0.34, FLOOR + 0.57), "fabric", "#3E7FB0", bevel=0.01)
    B("guitar_body", (0.32, 0.1, 0.42), (-1.25, HALF_W - 0.2, FLOOR + 0.3), "wood", "#C8803A", bevel=0.08)
    g = B("guitar_neck", (0.05, 0.03, 0.55), (-1.25, HALF_W - 0.17, FLOOR + 0.75), "wood", "#5C3B26")
    # коврик
    B("rug", (2.2, 1.0, 0.012), (-1.6, 0.0, FLOOR + 0.006), "fabric", "#7A4E8A", bevel=0.0)
    B("rug_band", (2.0, 0.8, 0.014), (-1.6, 0.0, FLOOR + 0.007), "fabric", "#C8A050", bevel=0.0)
    B("rug_in", (1.8, 0.6, 0.016), (-1.6, 0.0, FLOOR + 0.008), "fabric", "#7A4E8A", bevel=0.0)
    # потолочные светильники и гирлянда
    for i, x in enumerate((-2.6, -1.2, 0.4, 1.4)):
        CYL(f"ceiling_lamp{i}", 0.09, 0.03, ROOF - 0.11, "glow", "#FFF0D0", x=x, verts=12, emission="#FFE0B0",
            strength=6)
    cols = ["#FFD27A", "#FFB38A", "#FFF0B0", "#9AE0FF"]
    for s in (-1, 1):
        for i in range(16):
            x = X_REAR + 0.25 + i * (X_CAB - X_REAR - 0.5) / 15
            c = cols[i % 4]
            b = lp.ico(f"fairy{s}{i}", 0.025, (x, s * (HALF_W - 0.06), 2.93 - 0.04 * math.sin(i * 0.9) ** 2), subdiv=1)
            PARTS.append(pt.tag(b, "glow", c, emission=c, strength=6))
    # растение в подвесе и картина
    CYL("hang_pot", 0.09, 0.12, 2.55, "paint", "#E9E2D2", x=-0.6, y=0.75, verts=10)
    for i in range(7):
        lf = lp.ico(f"hang_leaf{i}", 0.06, (-0.6 + math.cos(i) * 0.1, 0.75 + math.sin(i) * 0.1, 2.5 - i * 0.07),
                    subdiv=1, scale=(1, 0.7, 1))
        PARTS.append(pt.tag(lf, "foliage", "#4E9A44"))
    B("hang_rope", (0.01, 0.01, 0.3), (-0.6, 0.75, 2.82), "plain", "#D8C9A8")
    B("poster", (0.5, 0.01, 0.36), (-0.55, HALF_W - 0.035, FLOOR + 1.45), "paint", "#F4E9D0", bevel=0.0)
    B("poster_m1", (0.36, 0.012, 0.16), (-0.6, HALF_W - 0.04, FLOOR + 1.4), "paint", "#5FA8B8", bevel=0.0)
    B("poster_m2", (0.16, 0.013, 0.22), (-0.45, HALF_W - 0.042, FLOOR + 1.5), "paint", "#E89A5A", bevel=0.0)
    # занавески
    for name, x, y, w in (("m1", 1.3, -1, 0.85), ("m2", -2.25, -1, 1.2), ("p1", 0.75, 1, 1.3), ("p2", -2.35, 1, 1.7)):
        for side in (-1, 1):
            B(f"curtain_{name}{side}", (0.14, 0.04, 0.78), (x + side * (w / 2 + 0.02), y * (HALF_W - 0.06),
                                                             2.0), "fabric", "#F2D23A", bevel=0.02)


def main():
    lp.reset_scene()
    log("кузов")
    body()
    cab()
    wheels()
    roof_stuff()
    door_and_awning()
    log("салон")
    cab_inside()
    desk_corner()
    esp32_corner()
    living()
    log(f"деталей {len(PARTS)}, запекание")
    # земля под машиной на время запекания — тень от днища и колёс
    g = lp.box("bake_ground", (30, 30, 0.02), (0, 0, -0.01))
    out = pt.bake_groups(PARTS, "rv", density=180, ao_distance=0.7, ao_samples=24)
    bpy.data.objects.remove(g)
    log("выгрузка")
    pt.export(lp.output_path(), out)
    log("готово")


main()
