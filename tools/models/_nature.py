"""Природа для карт ronreel: деревья, кусты, камни, трава, цветы, камыш.

Каждый образец строится один раз, запекается (painted.py) и потом
расставляется копиями, которые делят меш и текстуру (в .glb он один).
"""

import math
import random

import bpy
import bmesh
from mathutils import Vector

import lowpoly as lp
import painted as pt


def _jitter(obj, amount, seed):
    rnd = random.Random(seed)
    for v in obj.data.vertices:
        v.co += Vector((rnd.uniform(-amount, amount), rnd.uniform(-amount, amount), rnd.uniform(-amount, amount)))
    return obj


def _blob(name, r, loc, scale=(1, 1, 1), seed=0, jitter=0.12, subdiv=2):
    o = lp.ico(name, r, loc, subdiv=subdiv, scale=scale)
    _jitter(o, r * jitter, seed)
    return pt.smooth(o)


def pine(seed, leaf="#2F6B4A", bark="#6B4A33", height=7.0):
    rnd = random.Random(seed)
    parts = []
    t = lp.cylinder(f"pine{seed}_trunk", 0.22, height * 0.45, 0, verts=7, r_top=0.12)
    parts.append(pt.tag(t, "bark", bark))
    tiers = 4
    for i in range(tiers):
        k = i / tiers
        r = (1.0 - k * 0.72) * height * 0.24
        h = height * (0.38 - k * 0.05)
        z = height * 0.16 + k * height * 0.6
        c = lp.cone(f"pine{seed}_t{i}", r, r * 0.12, h, z, verts=10, jag=0.12, teeth=0.22, seed=seed * 7 + i,
                    rot=rnd.uniform(0, 6.28))
        parts.append(pt.tag(c, "foliage", leaf))
    return parts


def round_tree(seed, leaf="#5A9A3A", bark="#6E4B34", height=5.5):
    rnd = random.Random(seed)
    parts = []
    t = lp.cylinder(f"oak{seed}_trunk", 0.26, height * 0.55, 0, verts=7, r_top=0.15)
    parts.append(pt.tag(t, "bark", bark))
    # две толстые ветки
    for i, a in enumerate((0.6, 3.8)):
        b = lp.cylinder(f"oak{seed}_br{i}", 0.1, height * 0.3, 0, verts=6, r_top=0.05)
        lp.rotate(b, 0, 35, math.degrees(a))
        b.location = (0, 0, height * 0.38)
        parts.append(pt.tag(b, "bark", bark))
    crown_z = height * 0.68
    blobs = [(0, 0, crown_z + 0.4, 1.55)]
    for i in range(6):
        a = i / 6 * 6.28 + rnd.uniform(-0.3, 0.3)
        d = rnd.uniform(0.9, 1.3)
        blobs.append((math.cos(a) * d, math.sin(a) * d, crown_z + rnd.uniform(-0.4, 0.5), rnd.uniform(0.9, 1.2)))
    blobs.append((rnd.uniform(-0.3, 0.3), rnd.uniform(-0.3, 0.3), crown_z + 1.5, 1.0))
    s = height / 5.5
    for i, (x, y, z, r) in enumerate(blobs):
        o = _blob(f"oak{seed}_c{i}", r * s, (x * s, y * s, z), scale=(1, 1, 0.85), seed=seed * 13 + i)
        parts.append(pt.tag(o, "foliage", leaf))
    return parts


def bush(seed, leaf="#4F8F3A", size=1.0, flowers=None):
    rnd = random.Random(seed)
    parts = []
    for i in range(4):
        a = i / 4 * 6.28 + rnd.uniform(0, 1)
        r = rnd.uniform(0.38, 0.55) * size
        o = _blob(f"bush{seed}_{i}", r, (math.cos(a) * 0.35 * size, math.sin(a) * 0.35 * size, r * 0.7),
                  seed=seed * 5 + i, subdiv=1 if size < 0.6 else 2)
        parts.append(pt.tag(o, "foliage", leaf))
    if flowers:
        for i in range(7):
            a = rnd.uniform(0, 6.28)
            f = lp.ico(f"bush{seed}_f{i}", 0.06 * size, (math.cos(a) * 0.5 * size, math.sin(a) * 0.5 * size,
                                                         rnd.uniform(0.5, 0.85) * size), subdiv=1)
            parts.append(pt.tag(f, "plain", flowers))
    return parts


def rock(seed, color="#8C8F9A", size=1.0):
    o = lp.ico(f"rock{seed}", 0.6 * size, (0, 0, 0.15 * size), subdiv=1, scale=(1.2, 1.0, 0.65))
    _jitter(o, 0.14 * size, seed)
    return [pt.tag(o, "stone", color)]


def tuft(seed, color="#6FAE45", size=1.0):
    rnd = random.Random(seed)
    parts = []
    for i in range(7):
        a = rnd.uniform(0, 6.28)
        h = rnd.uniform(0.25, 0.45) * size
        c = lp.cone(f"tuft{seed}_{i}", 0.05 * size, 0.0, h, 0, verts=4)
        lp.rotate(c, rnd.uniform(-25, 25), rnd.uniform(-25, 25), 0)
        c.location = (math.cos(a) * 0.08 * size, math.sin(a) * 0.08 * size, h * 0.45)
        parts.append(pt.tag(c, "foliage", color))
    return parts


def flowers(seed, color="#F2E35A", size=1.0):
    rnd = random.Random(seed)
    parts = []
    for i in range(5):
        a = rnd.uniform(0, 6.28)
        d = rnd.uniform(0, 0.2) * size
        h = rnd.uniform(0.18, 0.32) * size
        st = lp.cylinder(f"fl{seed}_s{i}", 0.012, h, 0, verts=4, x=math.cos(a) * d, y=math.sin(a) * d)
        parts.append(pt.tag(st, "plain", "#4C8A36"))
        hd = lp.ico(f"fl{seed}_h{i}", 0.045 * size, (math.cos(a) * d, math.sin(a) * d, h), subdiv=1,
                    scale=(1, 1, 0.6))
        parts.append(pt.tag(hd, "plain", color))
    return parts


def reeds(seed, size=1.0):
    rnd = random.Random(seed)
    parts = []
    for i in range(9):
        a = rnd.uniform(0, 6.28)
        d = rnd.uniform(0, 0.25)
        h = rnd.uniform(0.8, 1.3) * size
        x, y = math.cos(a) * d, math.sin(a) * d
        st = lp.cylinder(f"reed{seed}_s{i}", 0.018, h, 0, verts=4, x=x, y=y, r_top=0.008)
        lp.rotate(st, rnd.uniform(-8, 8), rnd.uniform(-8, 8), 0, pivot=(x, y, 0))
        parts.append(pt.tag(st, "foliage", "#7E9E48"))
        if i % 3 == 0:
            top = lp.cylinder(f"reed{seed}_t{i}", 0.035, 0.18, h * 0.82, verts=6, x=x, y=y)
            lp.rotate(top, 0, 0, 0)
            parts.append(pt.tag(top, "plain", "#6A4428"))
    return parts


def lily(seed):
    rnd = random.Random(seed)
    parts = []
    for i in range(3):
        a = rnd.uniform(0, 6.28)
        d = rnd.uniform(0.2, 0.5)
        p = lp.cylinder(f"lily{seed}_{i}", rnd.uniform(0.18, 0.28), 0.02, 0, verts=9, x=math.cos(a) * d,
                        y=math.sin(a) * d)
        parts.append(pt.tag(p, "foliage", "#4E9A44"))
    f = lp.ico(f"lily{seed}_f", 0.08, (0, 0, 0.05), subdiv=1, scale=(1, 1, 0.6))
    parts.append(pt.tag(f, "plain", "#F4A6C8"))
    return parts


class Prototype:
    """Запечённый образец: несколько мешей, которые копируются вместе."""

    def __init__(self, name, parts, density=60, **bake):
        objs = pt.bake_groups(parts, name, density=density, **bake)
        self.name = name
        self.objs = objs
        for o in objs:
            o.hide_render = True  # образец не затеняет следующие запекания
        self.count = 0

    def place(self, loc, yaw=0.0, scale=1.0, tilt=(0.0, 0.0)):
        self.count += 1
        out = []
        for o in self.objs:
            c = o.copy()  # общий меш и материал
            c.name = f"{o.name}.{self.count:03d}"
            bpy.context.collection.objects.link(c)
            c.hide_render = False
            c.location = loc
            c.rotation_euler = (math.radians(tilt[0]), math.radians(tilt[1]), yaw)
            c.scale = (scale, scale, scale)
            out.append(c)
        return out

    def drop(self):
        """Убрать сам образец (копии остаются)."""
        for o in self.objs:
            bpy.data.objects.remove(o)
        self.objs = []
