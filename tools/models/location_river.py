"""Локация «берег реки»: поляна для дома на колёсах, костёр с лавочками,
мостки, река с камышом и кувшинками, лес вокруг, за рекой поля и деревня,
дальше холмы. Сам дом на колёсах — отдельная модель (camper_rv.py), на
поляне для него оставлено место.

Оси Blender: X вправо, Y от камеры вглубь (в движке это −Z), Z вверх.
Поляна вокруг лагеря ровная (z = 0), по ней персонаж ходит без подъёмов.

blender -b --python tools/models/location_river.py -- assets/models/location_river.glb
"""

import math
import os
import random
import sys
import time

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import lowpoly as lp
import painted as pt
import _nature as nat

T0 = time.time()


def log(msg):
    print(f"[{time.time() - T0:6.1f}s] {msg}", flush=True)


# ---------------------------------------------------------------- рельеф

RIVER_HALF = 4.2
WATER_Z = -0.45
CAMP = np.array([0.0, 1.5])
CAMP_FLAT = 8.0
PATH = np.array([(-75, -7), (-48, -3.5), (-28, -4.5), (-15, -2.5), (-8.0, 0.8)], np.float32)


def river_y(x):
    return 15.5 + 2.2 * np.sin(x * 0.055 + 0.6) + 0.9 * np.sin(x * 0.13 + 2.0)


def path_dist(x, y):
    p = np.stack([x, y], -1).reshape(-1, 2)
    best = np.full(len(p), 1e9, np.float32)
    for a, b in zip(PATH[:-1], PATH[1:]):
        ab = b - a
        t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
        q = a + t[:, None] * ab
        best = np.minimum(best, np.linalg.norm(p - q, axis=1))
    return best.reshape(np.shape(x))


def height(x, y):
    x = np.asarray(x, np.float32)
    y = np.asarray(y, np.float32)
    shape = x.shape
    x, y = x.ravel(), y.ravel()
    P = np.stack([x * 0.045, y * 0.045, np.zeros_like(x)], -1)
    h = 0.55 * pt.fbm(P, 3, 3)
    h += 0.15 * pt.fbm(P * 4.0, 2, 9)
    # дальний берег плавно поднимается к деревне, за спиной — лесной склон
    h += 4.5 * pt.smoothstep(26, 95, y) + 3.0 * pt.smoothstep(-12, -60, y)
    h += 2.0 * pt.smoothstep(25, 70, np.abs(x)) * pt.smoothstep(-5, 5, -y + 20)
    # ровная поляна лагеря
    dc = np.hypot(x - CAMP[0], y - CAMP[1])
    flat = 1 - pt.smoothstep(CAMP_FLAT, CAMP_FLAT + 6, dc)
    h *= 1 - flat
    # колея к лагерю чуть ниже
    h -= 0.12 * (1 - pt.smoothstep(1.0, 2.2, path_dist(x, y))) * (1 - flat)
    # русло
    d = np.abs(y - river_y(x))
    h -= 1.9 * (1 - pt.smoothstep(RIVER_HALF - 1.5, RIVER_HALF + 2.5, d))
    return h.reshape(shape)


# ---------------------------------------------------------------- цвета земли

def C(h):
    return pt.lin(h)


G_DARK, G_MID, G_LIGHT = C("#3F7D35"), C("#5FA13C"), C("#A2C24E")
SAND, MUD, BED = C("#D2B47A"), C("#7E6E4C"), C("#3D5E50")
DIRT, DIRT_DARK = C("#9C7448"), C("#6E4E32")
HEDGE = C("#2F5E35")
FIELDS = [C("#E4C35A"), C("#B9CF5C"), C("#A8764A"), C("#8E7FC2"), C("#F0D24A"), C("#7FB04A"), C("#D9A85A")]
HILL, HILL_TOP = C("#4F7C66"), C("#8A9AAE")
FLOWER = [C("#FFFFFF"), C("#FFE35A"), C("#FF8FB0"), C("#B9A0FF")]


def mix(a, b, t):
    t = np.asarray(t, np.float32)[..., None]
    return a * (1 - t) + b * t


def ground_paint(base, P, N, ao, bump=None):
    x, y, z = P[:, 0], P[:, 1], P[:, 2]
    n1 = pt.fbm(P * 0.06, 3, 1)
    n2 = pt.fbm(P * 0.5, 3, 2)
    stroke = pt.fbm(P * np.array([1.2, 6.0, 1.2], np.float32), 3, 4)
    col = mix(G_DARK, G_MID, pt.smoothstep(-0.5, 0.4, n1))
    col = mix(col, G_LIGHT, pt.smoothstep(0.15, 0.75, n2) * 0.55)
    col *= (1 + 0.22 * stroke)[:, None]
    # цветы точками
    v = pt.vnoise(P * 7.0, 5)
    pick = ((pt.vnoise(P * 0.7, 6) + 1) * 2).astype(int) % 4
    fl = np.stack(FLOWER)[pick]
    col = mix(col, fl, pt.smoothstep(0.78, 0.86, v) * 0.85 * (1 - pt.smoothstep(40, 60, np.abs(y - 5))))
    # поля за рекой: лоскуты с рядами и живыми изгородями
    a = 0.22
    u = x * math.cos(a) + y * math.sin(a)
    w = -x * math.sin(a) + y * math.cos(a)
    cu, cw = np.floor(u / 17.0), np.floor(w / 11.0)
    fid = (pt._hash(cu.astype(np.int64), cw.astype(np.int64), np.zeros_like(cu, np.int64), 3) * len(FIELDS)).astype(int)
    fc = np.stack(FIELDS)[np.minimum(fid, len(FIELDS) - 1)]
    rows = 0.88 + 0.12 * np.sin(u * 6.28 / 1.1 + fid)
    fc = fc * rows[:, None] * (1 + 0.12 * stroke)[:, None]
    eu = np.minimum(u / 17.0 - cu, 1 - (u / 17.0 - cu)) * 17.0
    ew = np.minimum(w / 11.0 - cw, 1 - (w / 11.0 - cw)) * 11.0
    edge = 1 - pt.smoothstep(0.35, 0.9, np.minimum(eu, ew))
    fc = mix(fc, HEDGE, edge)
    village = 1 - pt.smoothstep(10, 18, np.hypot(x - 14, y - 66))
    fmask = pt.smoothstep(27, 31, y + 2.5 * n1) * (1 - village) * (1 - pt.smoothstep(150, 170, np.hypot(x, y)))
    col = mix(col, fc, fmask)
    # колея и вытоптанные места
    pd = path_dist(x, y)
    track = (1 - pt.smoothstep(0.9, 1.7, pd)) * (0.8 + 0.2 * n2)
    ruts = 1 - pt.smoothstep(0.1, 0.25, np.abs(np.abs(pd - 0.0) - 0.75))
    col = mix(col, DIRT, track)
    col = mix(col, DIRT_DARK, track * ruts * 0.5)
    worn = (1 - pt.smoothstep(1.4, 2.9, np.hypot(x - 3.2, y - 3.0) + 0.6 * n2))
    worn = np.maximum(worn, (1 - pt.smoothstep(0.6, 1.6, np.hypot(x - 1.6, (y + 0.2) * 0.5) + 0.5 * n2)) * 0.7)
    col = mix(col, DIRT, worn)
    # склоны — земля
    steep = 1 - pt.smoothstep(0.78, 0.93, N[:, 2])
    col = mix(col, DIRT, steep * 0.7)
    # берег: песок, ил, дно
    d = np.abs(y - river_y(x))
    sand = 1 - pt.smoothstep(RIVER_HALF + 0.3, RIVER_HALF + 1.8, d + 0.7 * n2)
    col = mix(col, SAND, sand)
    col = mix(col, MUD, pt.smoothstep(WATER_Z + 0.15, WATER_Z - 0.1, z))
    col = mix(col, BED, pt.smoothstep(WATER_Z - 0.1, WATER_Z - 1.0, z))
    if bump is not None:
        hb = bump(x, y)
        col = mix(col, HILL * (1 + 0.15 * stroke)[:, None], pt.smoothstep(0.5, 6, hb))
        col = mix(col, HILL_TOP, pt.smoothstep(18, 34, z) * 0.7)
    tz = np.clip(N[:, 2], 0, 1)
    col *= (0.88 + 0.12 * tz)[:, None]
    occ = np.clip(ao, 0, 1) ** 1.4
    col = col * (0.4 + 0.6 * occ)[:, None] + ((1 - occ) * 0.03)[:, None] * pt.COOL
    return np.clip(col, 0, 1)


WATER_SHALLOW, WATER_DEEP, FOAM = C("#86E0CF"), C("#2D86A8"), C("#E8FBF6")


def water_paint(base, P, N, ao):
    x, y = P[:, 0], P[:, 1]
    depth = WATER_Z - height(x, y)
    col = mix(WATER_SHALLOW, WATER_DEEP, pt.smoothstep(0.05, 1.2, depth))
    flow = pt.fbm(P * np.array([0.15, 1.4, 0.0], np.float32) + np.array([0, 0, 3.3], np.float32), 4, 8)
    col *= (1 + 0.18 * flow)[:, None]
    lines = np.abs(np.sin((y + 1.8 * pt.fbm(P * 0.12, 3, 9)) * 2.4 + x * 0.05))
    streak = (1 - pt.smoothstep(0.0, 0.08, lines)) * pt.smoothstep(0.2, 0.6, pt.fbm(P * np.array([0.08, 0.5, 0], np.float32), 2, 12))
    col = mix(col, FOAM, streak * 0.35)
    col = mix(col, FOAM, (1 - pt.smoothstep(0.0, 0.12, depth)) * 0.7)
    occ = np.clip(ao, 0, 1)
    col *= (0.55 + 0.45 * occ)[:, None]
    return np.clip(col, 0, 1)


# ---------------------------------------------------------------- меши

def grid_mesh(name, xs, ys, zfn):
    X, Y = np.meshgrid(xs, ys)
    Z = zfn(X, Y)
    verts = np.stack([X, Y, Z], -1).reshape(-1, 3)
    nx, ny = len(xs), len(ys)
    i = np.arange(nx - 1)
    j = np.arange(ny - 1)
    I, J = np.meshgrid(i, j)
    a = (J * nx + I).ravel()
    faces = np.stack([a, a + 1, a + nx + 1, a + nx], -1)
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts.tolist(), [], faces.tolist())
    me.update()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    return o


def split_by(obj, keep, name):
    """Отрезать от меша грани, у которых центр удовлетворяет keep(x, y)."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    drop = [f for f in bm.faces if not keep(*f.calc_center_median().xy)]
    bmesh.ops.delete(bm, geom=drop, context="FACES")
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    return o


def hills_bump(x, y):
    r = np.hypot(x, y - 20)
    P = np.stack([x * 0.012, y * 0.012, np.full_like(x, 4.0)], -1).reshape(-1, 3)
    n = (pt.fbm(P, 4, 31).reshape(np.shape(x)) + 1) * 0.5
    return pt.smoothstep(90, 150, r) * (8 + 34 * n)


def ring_mesh(name):
    angs = np.linspace(0, 2 * math.pi, 97)[:-1]
    rads = np.array([70, 85, 100, 115, 130, 150, 175, 205, 240, 280], np.float32)
    verts = []
    for r in rads:
        for a in angs:
            x, y = r * math.cos(a), 20 + r * math.sin(a)
            verts.append((x, y))
    v = np.array(verts, np.float32)
    inside = (np.abs(v[:, 0]) < 69) & (v[:, 1] > -59) & (v[:, 1] < 94)
    z = height(v[:, 0], v[:, 1]) + hills_bump(v[:, 0], v[:, 1]) - 0.6 * inside
    nA = len(angs)
    faces = []
    for ri in range(len(rads) - 1):
        for ai in range(nA):
            a0 = ri * nA + ai
            a1 = ri * nA + (ai + 1) % nA
            faces.append((a0, a0 + nA, a1 + nA, a1))
    me = bpy.data.meshes.new(name)
    me.from_pydata(np.concatenate([v, z[:, None]], 1).tolist(), [], faces)
    me.update()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    return o


# ---------------------------------------------------------------- деревня

def house(seed, wall="#F1E6D0", roof="#C8553D", size=(6.0, 4.5, 3.0)):
    rnd = random.Random(seed)
    sx, sy, sz = size
    parts = []
    w = lp.box(f"h{seed}_wall", (sx, sy, sz), (0, 0, sz / 2), bevel=0.05)
    parts.append(pt.tag(w, "wall", wall))
    # двускатная крыша: две наклонные плиты
    rh = sy * 0.42
    slope = math.degrees(math.atan2(rh, sy / 2))
    ln = math.hypot(sy / 2, rh) + 0.35
    for s in (-1, 1):
        r = lp.box(f"h{seed}_roof{s}", (sx + 0.6, ln, 0.16), (0, s * sy / 4, sz + rh / 2), bevel=0.03)
        lp.rotate(r, -s * slope, 0, 0)
        parts.append(pt.tag(r, "roof", roof))
    # фронтоны
    import bmesh
    for s in (-1, 1):
        bm = bmesh.new()
        vs = [bm.verts.new((s * sx / 2, -sy / 2, sz)), bm.verts.new((s * sx / 2, sy / 2, sz)),
              bm.verts.new((s * sx / 2, 0, sz + rh))]
        bm.faces.new(vs if s > 0 else vs[::-1])
        me = bpy.data.meshes.new(f"h{seed}_g{s}")
        bm.to_mesh(me)
        bm.free()
        g = bpy.data.objects.new(f"h{seed}_g{s}", me)
        bpy.context.collection.objects.link(g)
        parts.append(pt.tag(g, "wall", wall))
    c = lp.box(f"h{seed}_chim", (0.5, 0.5, 1.4), (sx * 0.25, sy * 0.15, sz + rh * 0.8), bevel=0.03)
    parts.append(pt.tag(c, "stone", "#9A6A55"))
    for i in range(3):
        x = (-0.33 + i * 0.33) * sx
        win = lp.box(f"h{seed}_w{i}", (0.7, 0.06, 0.8), (x, -sy / 2 - 0.02, sz * 0.55))
        pt.tag(win, "glow", "#FFC46A", emission="#FFB050", strength=2.5 if rnd.random() < 0.6 else 0.0)
        parts.append(win)
    d = lp.box(f"h{seed}_door", (0.8, 0.06, 1.7), (sx * 0.4, -sy / 2 - 0.02, 0.85))
    parts.append(pt.tag(d, "wood_v", "#7A4E30"))
    return parts


def windmill(seed=1):
    parts = []
    t = lp.cylinder("mill_tower", 2.0, 8.0, 0, verts=8, r_top=1.3)
    parts.append(pt.tag(t, "wall", "#EDE3CF"))
    cap = lp.cone("mill_cap", 1.6, 0.2, 2.0, 8.0, verts=8)
    parts.append(pt.tag(cap, "roof", "#B8483A"))
    for i in range(4):
        b = lp.box(f"mill_blade{i}", (0.7, 0.1, 5.5), (0, -1.7, 8.6 + 2.75))
        lp.rotate(b, 0, i * 90 + 20, 0, pivot=(0, -1.7, 8.6))
        parts.append(pt.tag(b, "wood_v", "#E8D9B8"))
    hub = lp.cylinder("mill_hub", 0.35, 0.6, 0, verts=8)
    lp.rotate(hub, 90, 0, 0)
    hub.location = (0, -1.4, 8.6)
    parts.append(pt.tag(hub, "wood", "#5C3D28"))
    d = lp.box("mill_door", (0.9, 0.1, 1.8), (0, -1.95, 0.9))
    parts.append(pt.tag(d, "wood_v", "#6E4630"))
    return parts


def church():
    parts = house(99, wall="#F4EEE0", roof="#4E6FA8", size=(9.0, 6.0, 5.0))
    t = lp.box("ch_tower", (3.0, 3.0, 11.0), (5.6, 0, 5.5), bevel=0.05)
    parts.append(pt.tag(t, "wall", "#F4EEE0"))
    s = lp.cone("ch_spire", 2.1, 0.05, 5.0, 11.0, verts=4, rot=math.radians(45))
    parts.append(pt.tag(s, "roof", "#4E6FA8"))
    return parts


def haystack(seed):
    h = lp.cylinder(f"hay{seed}", 0.9, 1.0, 0, verts=10)
    top = lp.ico(f"hay{seed}_t", 0.9, (0, 0, 1.0), subdiv=1, scale=(1, 1, 0.7))
    return [pt.tag(h, "field", "#E2C15C"), pt.tag(top, "field", "#E2C15C")]


# ---------------------------------------------------------------- лагерь

def campfire(parts, cx, cy):
    rnd = random.Random(3)
    for i in range(11):
        a = i / 11 * 6.28
        s = lp.ico(f"fire_stone{i}", 0.17, (cx + math.cos(a) * 0.62, cy + math.sin(a) * 0.62, 0.06), subdiv=1,
                   scale=(1.2, 1.0, 0.75))
        nat._jitter(s, 0.03, i)
        parts.append(pt.tag(s, "stone", "#8C8A94"))
    ash = lp.cylinder("fire_ash", 0.55, 0.03, 0, verts=12, x=cx, y=cy)
    parts.append(pt.tag(ash, "plain", "#3A3434"))
    for i in range(5):
        lg = lp.cylinder(f"fire_log{i}", 0.07, 0.75, 0, verts=6)
        lp.rotate(lg, 62, 0, i * 72 + rnd.uniform(-10, 10))
        lg.location = (cx, cy, 0.17)
        parts.append(pt.tag(lg, "bark", "#5C3B26"))
    for i in range(7):
        e = lp.ico(f"fire_ember{i}", 0.06, (cx + rnd.uniform(-0.3, 0.3), cy + rnd.uniform(-0.3, 0.3), 0.06), subdiv=1)
        parts.append(pt.tag(e, "glow", "#FF6A1A", emission="#FF5A10", strength=6.0))
    for i, (r, h, dx, dy, col, st) in enumerate([(0.3, 0.95, 0, 0, "#FF8A2A", 9.0), (0.2, 0.7, 0.12, 0.08, "#FFC24A", 12.0),
                                                 (0.17, 0.6, -0.12, -0.05, "#FFD86A", 12.0)]):
        f = lp.cone(f"flame{i}", r, 0.0, h, 0.05, verts=7, jag=0.2, seed=i)
        f.location = (cx + dx, cy + dy, 0.05 + h / 2)
        parts.append(pt.tag(f, "glow", col, emission=col, strength=st))


def log_bench(parts, name, cx, cy, yaw, length=2.2):
    lg = lp.cylinder(f"{name}_log", 0.21, length, 0, verts=9)
    lp.rotate(lg, 0, 90, 0)
    lg.location = (0, 0, 0.23)
    tops = lp.box(f"{name}_top", (length, 0.3, 0.04), (0, 0, 0.42), bevel=0.01)
    chocks = []
    for s in (-1, 1):
        c = lp.box(f"{name}_ch{s}", (0.18, 0.42, 0.14), (s * length * 0.35, 0, 0.06), bevel=0.02)
        chocks.append(c)
    objs = [lg, tops] + chocks
    for o in objs:
        lp.rotate(o, 0, 0, yaw, pivot=(0, 0, 0))
        o.location.x += cx
        o.location.y += cy
    parts.append(pt.tag(lg, "bark", "#7A5236"))
    parts.append(pt.tag(tops, "wood", "#A87A4E"))
    for c in chocks:
        parts.append(pt.tag(c, "wood", "#6A4630"))


def plank_bench(parts, name, cx, cy, yaw):
    objs = []
    for i in range(3):
        objs.append(pt.tag(lp.box(f"{name}_p{i}", (1.7, 0.13, 0.05), (0, (i - 1) * 0.14, 0.44), bevel=0.012),
                           "wood", "#B07E50"))
    for s in (-1, 1):
        objs.append(pt.tag(lp.box(f"{name}_l{s}", (0.08, 0.42, 0.42), (s * 0.68, 0, 0.21), bevel=0.012),
                           "wood", "#7C5436"))
    back = lp.box(f"{name}_back", (1.7, 0.05, 0.3), (0, 0.24, 0.78), bevel=0.012)
    lp.rotate(back, -12, 0, 0)
    objs.append(pt.tag(back, "wood", "#B07E50"))
    for s in (-1, 1):
        objs.append(pt.tag(lp.box(f"{name}_bp{s}", (0.07, 0.05, 0.42), (s * 0.68, 0.22, 0.62), bevel=0.01),
                           "wood", "#7C5436"))
    for o in objs:
        lp.rotate(o, 0, 0, yaw, pivot=(0, 0, 0))
        o.location.x += cx
        o.location.y += cy
    parts.extend(objs)


def camp_chair(parts, name, cx, cy, yaw, fabric="#2E7FA8"):
    objs = []
    seat = lp.box(f"{name}_seat", (0.5, 0.46, 0.05), (0, 0, 0.42), bevel=0.02)
    lp.rotate(seat, 6, 0, 0)
    objs.append(pt.tag(seat, "fabric", fabric))
    back = lp.box(f"{name}_back", (0.5, 0.05, 0.5), (0, 0.24, 0.72), bevel=0.02)
    lp.rotate(back, -14, 0, 0)
    objs.append(pt.tag(back, "fabric", fabric))
    for sx in (-1, 1):
        for sy in (-1, 1):
            leg = lp.cylinder(f"{name}_leg{sx}{sy}", 0.015, 0.47, 0, verts=5, x=sx * 0.24, y=sy * 0.2)
            objs.append(pt.tag(leg, "metal", "#3A3E44"))
        arm = lp.box(f"{name}_arm{sx}", (0.05, 0.46, 0.03), (sx * 0.28, 0.0, 0.6))
        objs.append(pt.tag(arm, "metal", "#3A3E44"))
    for o in objs:
        lp.rotate(o, 0, 0, yaw, pivot=(0, 0, 0))
        o.location.x += cx
        o.location.y += cy
    parts.extend(objs)


def dock(parts, cx, y0, y1, width=1.5, top=0.1):
    n = int((y1 - y0) / 0.32)
    for i in range(n):
        y = y0 + (i + 0.5) * (y1 - y0) / n
        p = lp.box(f"dock_p{i}", (width, 0.28, 0.06), (cx, y, top - 0.03), bevel=0.01, rot=(0, 0, (i % 3 - 1) * 1.2))
        parts.append(pt.tag(p, "wood", "#A27A54" if i % 4 else "#8F6A48"))
    for i, y in enumerate(np.linspace(y0 + 0.3, y1 - 0.15, 5)):
        for s in (-1, 1):
            hb = float(height(np.array([cx + s * width / 2]), np.array([y]))[0])
            bottom = min(hb, WATER_Z) - 0.6
            post = lp.cylinder(f"dock_post{i}{s}", 0.09, top + 0.25 - bottom, bottom, verts=7, x=cx + s * (width / 2 - 0.05), y=y)
            parts.append(pt.tag(post, "bark", "#5E4430"))


def canoe(parts, cx, cy, yaw):
    o = lp.ico("canoe", 1.0, (0, 0, 0), subdiv=2, scale=(2.2, 0.42, 0.3))
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.z > 0.04], context="VERTS")
    bm.to_mesh(o.data)
    bm.free()
    o.modifiers.new("solid", "SOLIDIFY").thickness = 0.04
    o.location = (cx, cy, 0.3)
    lp.rotate(o, 6, 0, yaw)
    parts.append(pt.smooth(pt.tag(o, "paint", "#D8572F")))
    for i in (-0.6, 0.6):
        s = lp.box(f"canoe_seat{i}", (0.18, 0.7, 0.04), (i, 0, 0.0))
        s.location = (cx + i * math.cos(math.radians(yaw)), cy + i * math.sin(math.radians(yaw)), 0.25)
        lp.rotate(s, 0, 0, yaw)
        parts.append(pt.tag(s, "wood", "#B8895A"))


def lantern_post(parts, x, y):
    p = lp.box("lantern_post", (0.08, 0.08, 1.8), (x, y, 0.9), bevel=0.01)
    parts.append(pt.tag(p, "wood_v", "#6A4630"))
    arm = lp.box("lantern_arm", (0.45, 0.06, 0.06), (x + 0.2, y, 1.78))
    parts.append(pt.tag(arm, "wood", "#6A4630"))
    l = lp.box("lantern_glass", (0.16, 0.16, 0.22), (x + 0.38, y, 1.58), bevel=0.02)
    parts.append(pt.tag(l, "glow", "#FFD27A", emission="#FFB040", strength=8.0))
    c = lp.cone("lantern_cap", 0.14, 0.02, 0.1, 1.69, verts=4, rot=math.radians(45))
    c.location = (x + 0.38, y, 1.74)
    parts.append(pt.tag(c, "metal", "#2E2E33"))


def firewood(parts, x, y):
    for row in range(3):
        for i in range(5 - row):
            lg = lp.cylinder(f"wood_{row}_{i}", 0.11, 0.9, 0, verts=7)
            lp.rotate(lg, 90, 0, 0)
            lg.location = (x + (i - (4 - row) / 2) * 0.23, y + 0.45, 0.11 + row * 0.2)
            parts.append(pt.tag(lg, "bark", "#7A5236" if (i + row) % 2 else "#8E6340"))


def hammock(parts, a, b, sag=0.55, z=1.15, color="#D9643A"):
    import bmesh
    a, b = np.array(a, np.float32), np.array(b, np.float32)
    n, m = 14, 4
    bm = bmesh.new()
    rows = []
    d = b - a
    side = np.array([-d[1], d[0]]) / np.linalg.norm(d)
    for i in range(n + 1):
        t = i / n
        p = a + d * t
        zz = z - sag * 4 * t * (1 - t)
        width = 0.45 * math.sin(math.pi * min(max(t, 0.12), 0.88))
        row = []
        for j in range(m + 1):
            s = (j / m - 0.5) * 2
            q = p + side * s * width
            row.append(bm.verts.new((q[0], q[1], zz + 0.08 * s * s)))
        rows.append(row)
    for i in range(n):
        for j in range(m):
            bm.faces.new((rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1]))
    me = bpy.data.meshes.new("hammock")
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new("hammock", me)
    bpy.context.collection.objects.link(o)
    o.modifiers.new("solid", "SOLIDIFY").thickness = 0.03
    parts.append(pt.smooth(pt.tag(o, "fabric", color)))
    for end, other in ((a, b), (b, a)):
        dd = (other - end) / np.linalg.norm(other - end)
        p0 = np.array([*end, z + 0.35])
        p1 = np.array([*(end + dd * 0.35), z - 0.05])
        rope = lp.cylinder("rope", 0.012, float(np.linalg.norm(p1 - p0)), 0, verts=4)
        from mathutils import Vector
        v = Vector((p1 - p0).tolist())
        rope.rotation_mode = "QUATERNION"
        rope.rotation_quaternion = v.to_track_quat("Z", "Y")
        rope.location = ((p0 + p1) / 2).tolist()
        parts.append(pt.tag(rope, "plain", "#D8C9A8"))


def string_lights(parts, a, b, sag=0.5, n=14, name="lights"):
    a, b = np.array(a, np.float32), np.array(b, np.float32)
    cols = ["#FFD27A", "#FFB38A", "#FFF0B0", "#9AE0FF"]
    from mathutils import Vector
    prev = None
    for i in range(n + 1):
        t = i / n
        p = a + (b - a) * t
        p[2] -= sag * 4 * t * (1 - t)
        if prev is not None:
            seg = lp.cylinder(f"{name}_w{i}", 0.006, float(np.linalg.norm(p - prev)), 0, verts=3)
            seg.rotation_mode = "QUATERNION"
            seg.rotation_quaternion = Vector((p - prev).tolist()).to_track_quat("Z", "Y")
            seg.location = ((prev + p) / 2).tolist()
            parts.append(pt.tag(seg, "plain", "#2A2A2A"))
        if 0 < i < n:
            c = cols[i % len(cols)]
            bulb = lp.ico(f"{name}_b{i}", 0.04, (p[0], p[1], p[2] - 0.05), subdiv=1)
            parts.append(pt.tag(bulb, "glow", c, emission=c, strength=7.0))
        prev = p


# ---------------------------------------------------------------- сборка

def main():
    lp.reset_scene()
    rnd = random.Random(42)

    log("образцы природы")
    protos = {
        "pine": [nat.Prototype(f"pine{i}", nat.pine(i, leaf=c, height=h)) for i, (c, h) in
                 enumerate([("#2F6B4A", 8.0), ("#356F43", 6.5), ("#2B5F4E", 9.5)])],
        "oak": [nat.Prototype(f"oak{i}", nat.round_tree(i, leaf=c, height=h)) for i, (c, h) in
                enumerate([("#5A9A3A", 5.5), ("#6FAA3E", 6.2), ("#4C8E40", 5.0), ("#D98A3A", 5.4)])],
        "bush": [nat.Prototype(f"bush{i}", nat.bush(i, leaf=c, size=s, flowers=f)) for i, (c, s, f) in
                 enumerate([("#4F8F3A", 1.0, None), ("#5E9E3A", 0.8, "#FF8FB0"), ("#3F7F45", 1.2, None),
                            ("#6AA845", 0.7, "#FFE35A")])],
        "rock": [nat.Prototype(f"rock{i}", nat.rock(i, size=s), density=80) for i, s in enumerate([1.0, 0.6, 1.5])],
        "tuft": [nat.Prototype(f"tuft{i}", nat.tuft(i, color=c), density=40) for i, c in
                 enumerate(["#6FAE45", "#86BA4C", "#5A9A40"])],
        "flower": [nat.Prototype(f"flower{i}", nat.flowers(i, color=c), density=40) for i, c in
                   enumerate(["#FFFFFF", "#FFE35A", "#FF8FB0", "#B9A0FF"])],
        "reeds": [nat.Prototype("reeds0", nat.reeds(0), density=40)],
        "lily": [nat.Prototype("lily0", nat.lily(0), density=40)],
    }
    log("образцы деревни")
    village = {
        "house": [nat.Prototype(f"house{i}", house(i, wall=w, roof=r, size=s), density=14) for i, (w, r, s) in
                  enumerate([("#F1E6D0", "#C8553D", (6, 4.5, 3)), ("#F4E9D8", "#D9773F", (5, 4, 2.6)),
                             ("#E8DCC4", "#8A4A3A", (7, 5, 3.4)), ("#F6F0E2", "#4E6FA8", (5.5, 4.2, 2.8))])],
        "mill": [nat.Prototype("mill", windmill(), density=14)],
        "church": [nat.Prototype("church", church(), density=12)],
        "hay": [nat.Prototype("hay", haystack(0), density=14)],
    }

    log("земля, вода, холмы")
    xs = np.arange(-70, 70.01, 1.0, dtype=np.float32)
    ys = np.arange(-60, 95.01, 1.0, dtype=np.float32)
    full = grid_mesh("ground_all", xs, ys, height)
    near = split_by(full, lambda x, y: -26 < x < 26 and -20 < y < 24, "ground_near")
    far = split_by(full, lambda x, y: not (-26 < x < 26 and -20 < y < 24), "ground_far")
    bpy.data.objects.remove(full)
    for o in (near, far):
        pt.smooth(o)
    hills = pt.smooth(ring_mesh("hills"))
    wx = np.arange(-70, 70.01, 2.0, dtype=np.float32)
    wv = []
    wf = []
    for i, x in enumerate(wx):
        cy = float(river_y(x))
        for j, dy in enumerate((-7.0, -3.5, 0.0, 3.5, 7.0)):
            wv.append((float(x), cy + dy, WATER_Z))
    for i in range(len(wx) - 1):
        for j in range(4):
            a = i * 5 + j
            wf.append((a, a + 5, a + 6, a + 1))
    me = bpy.data.meshes.new("water")
    me.from_pydata(wv, [], wf)
    water = bpy.data.objects.new("water", me)
    bpy.context.collection.objects.link(water)
    for o in (near, far, hills, water):
        o["kind"] = "ground"

    log("лагерь")
    camp = []
    campfire(camp, 3.2, 3.0)
    log_bench(camp, "bench_fire", 3.2, 4.85, 0)       # смотрит на костёр и в кадр
    log_bench(camp, "bench_side", 5.15, 2.8, 90, length=1.9)
    plank_bench(camp, "bench_view", -0.6, 6.4, 0)     # лавочка с видом на реку
    camp_chair(camp, "chair_a", 1.45, 2.1, -120)
    camp_chair(camp, "chair_b", -4.6, -0.9, 200, fabric="#C9503A")
    camp_chair(camp, "chair_c", -3.6, -1.2, 160, fabric="#2E8F6A")
    t = lp.box("camp_table", (0.9, 0.6, 0.04), (-4.1, -0.25, 0.7), bevel=0.015)
    camp.append(pt.tag(t, "wood", "#B48A5E"))
    for sx in (-1, 1):
        for sy in (-1, 1):
            camp.append(pt.tag(lp.cylinder(f"table_leg{sx}{sy}", 0.018, 0.7, 0, verts=5, x=-4.1 + sx * 0.4,
                                           y=-0.25 + sy * 0.25), "metal", "#3A3E44"))
    mug = lp.cylinder("camp_mug", 0.045, 0.1, 0.72, verts=8, x=-3.9, y=-0.2)
    camp.append(pt.tag(mug, "paint", "#2F7FC4"))
    dock(camp, 6.6, 8.6, 15.0)
    canoe(camp, 9.8, 10.2, 18)
    lantern_post(camp, 1.3, 5.9)
    firewood(camp, -7.6, 1.5)
    hammock(camp, (-11.0, -4.2), (-11.6, -0.6))
    string_lights(camp, (-0.9, -1.4, 2.35), (2.6, 5.6, 2.2), sag=0.45, n=16)
    cooler = lp.box("cooler", (0.55, 0.38, 0.38), (-2.4, -1.65, 0.19), bevel=0.04)
    camp.append(pt.tag(cooler, "paint", "#3E9AD6"))
    camp.append(pt.tag(lp.box("cooler_lid", (0.57, 0.4, 0.06), (-2.4, -1.65, 0.39), bevel=0.02), "paint", "#F2F2EE"))
    camp_objs = pt.bake_groups(camp, "camp", density=150, ao_distance=0.8)

    log("расстановка природы")
    placed = []

    def put(kind, x, y, yaw=None, scale=1.0, sink=0.08, tilt=(0, 0)):
        z = float(height(np.array([x]), np.array([y]))[0]) - sink
        p = rnd.choice(protos.get(kind) or village[kind])
        placed.extend(p.place((x, y, z), rnd.uniform(0, 6.28) if yaw is None else yaw, scale, tilt))

    # опорные деревья у лагеря (гамак между ними)
    protos_oak = protos["oak"]
    put("oak", -11.0, -4.55, scale=1.05)
    put("oak", -11.6, -0.25, scale=0.95)
    put("pine", -10.5, 6.5, scale=1.1)
    put("oak", 12.5, 1.5, scale=1.15)
    put("pine", 14.5, -4.0, scale=1.0)
    put("oak", -8.5, -9.5, scale=1.1)

    def forest_density(x, y):
        d = abs(y - float(river_y(x)))
        if d < RIVER_HALF + 3.0:
            return 0.0
        dc = math.hypot(x - CAMP[0], y - CAMP[1])
        if dc < 12.5:
            return 0.0
        if float(path_dist(np.array([x]), np.array([y]))) < 3.2:
            return 0.0
        far_bank = y > float(river_y(x)) + 3
        if far_bank:
            if math.hypot(x - 14, y - 66) < 16:
                return 0.04
            if y < float(river_y(x)) + 13:
                return 0.35 if (x < -8 or x > 26) else 0.12
            return 0.05
        if x < -9 or y < -8:
            return 0.9
        if x > 15:
            return 0.6
        return 0.08

    trees = 0
    for _ in range(9000):
        x = rnd.uniform(-68, 68)
        y = rnd.uniform(-58, 92)
        if rnd.random() < forest_density(x, y) * 0.22:
            kind = "pine" if rnd.random() < (0.55 if y < 0 else 0.3) else "oak"
            put(kind, x, y, scale=rnd.uniform(0.85, 1.25))
            trees += 1
    log(f"деревьев {trees}")
    for _ in range(140):
        x, y = rnd.uniform(-40, 40), rnd.uniform(-30, 40)
        if forest_density(x, y) > 0 or rnd.random() < 0.1:
            dc = math.hypot(x - CAMP[0], y - CAMP[1])
            if dc > 6 and abs(y - float(river_y(x))) > RIVER_HALF + 1.5:
                put("bush", x, y, scale=rnd.uniform(0.8, 1.3), sink=0.15)
    # камни, камыш и кувшинки у воды
    for _ in range(70):
        x = rnd.uniform(-45, 45)
        side = rnd.choice((-1, 1))
        y = float(river_y(x)) + side * rnd.uniform(RIVER_HALF - 0.6, RIVER_HALF + 1.8)
        if abs(x - 6.6) < 1.5:
            continue
        put("rock", x, y, scale=rnd.uniform(0.6, 1.4), sink=0.12, tilt=(rnd.uniform(-10, 10), rnd.uniform(-10, 10)))
    for _ in range(80):
        x = rnd.uniform(-45, 45)
        if 4.5 < x < 11.5:
            continue
        side = rnd.choice((-1, 1))
        y = float(river_y(x)) + side * rnd.uniform(RIVER_HALF - 1.0, RIVER_HALF + 0.4)
        put("reeds", x, y, scale=rnd.uniform(0.8, 1.2), sink=0.05)
    for _ in range(22):
        x = rnd.uniform(-35, 35)
        if 4.0 < x < 9.5:
            continue
        side = rnd.choice((-1, 1))
        y = float(river_y(x)) + side * rnd.uniform(RIVER_HALF - 2.8, RIVER_HALF - 1.6)
        p = protos["lily"][0]
        placed.extend(p.place((x, y, WATER_Z + 0.01), rnd.uniform(0, 6.28), rnd.uniform(0.8, 1.3)))
    # трава и цветы вокруг лагеря
    for _ in range(1400):
        x, y = rnd.uniform(-35, 35), rnd.uniform(-25, 30)
        d = abs(y - float(river_y(x)))
        if d < RIVER_HALF + 0.8:
            continue
        if math.hypot(x - 3.2, y - 3.0) < 2.4 or float(path_dist(np.array([x]), np.array([y]))) < 1.6:
            continue
        if -7.2 < x < 1.2 and -2.6 < y < 3.6:   # место дома на колёсах и навеса
            continue
        if math.hypot(x - CAMP[0], y - CAMP[1]) < 4 and rnd.random() < 0.6:
            continue
        if rnd.random() < 0.82:
            put("tuft", x, y, scale=rnd.uniform(0.8, 1.5), sink=0.02)
        else:
            put("flower", x, y, scale=rnd.uniform(0.9, 1.3), sink=0.02)

    log("деревня")
    rv = random.Random(7)
    spots = [(6, 62), (11, 60), (17, 61), (22, 64), (8, 68), (14, 70), (20, 70), (26, 68), (3, 66), (17, 66)]
    for i, (x, y) in enumerate(spots):
        put("house", x + rv.uniform(-1, 1), y + rv.uniform(-1, 1), yaw=math.radians(rv.choice([0, 8, -8, 90, 180])),
            scale=1.0, sink=0.3)
    put("church", 12.0, 75.0, yaw=0.0, sink=0.4)
    put("mill", 33.0, 72.0, yaw=math.radians(-25), sink=0.3)
    for i in range(14):
        put("hay", rv.uniform(-20, 45), rv.uniform(36, 56), sink=0.1)
    for i in range(18):
        a = rv.uniform(0, 6.28)
        put("oak", 14 + math.cos(a) * rv.uniform(10, 17), 66 + math.sin(a) * rv.uniform(8, 14),
            scale=rv.uniform(0.9, 1.3))

    for group in list(protos.values()) + list(village.values()):
        for p in group:
            p.drop()

    log("запекание земли")
    pt.bake(near, painter=ground_paint, size=2048, uv="top", ao_distance=3.0, ao_samples=20, rough=0.95)
    log("дальняя земля")
    pt.bake(far, painter=ground_paint, size=2048, uv="top", ao_distance=4.0, ao_samples=12, rough=0.95)
    log("холмы")
    pt.bake(hills, painter=lambda b, P, N, ao: ground_paint(b, P, N, ao, bump=hills_bump), size=1024, uv="top",
            ao_distance=6.0, ao_samples=8, rough=0.95)
    log("вода")
    pt.bake(water, painter=water_paint, size=1024, uv="top", ao_distance=2.0, ao_samples=16, rough=0.3)
    log("выгрузка")
    pt.export(lp.output_path())
    log("готово")


main()
