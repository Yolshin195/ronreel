"""Свалка идей: будильник с двумя звонками, циферблатом и ножками."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(body="#C8323E", face="#F7F5EE", hand="#1A1E29", bell="#E9B048", leg="#2B3247")
body = lp.cylinder("body", 0.15, 0.08, 0.0, verts=16, mat=m["body"], bevel=0.015, segments=2)
lp.rotate(body, rx=90, pivot=(0, 0, 0))
body.location = (0, 0, 0.19)
face = lp.cylinder("face", 0.12, 0.01, 0.0, verts=16, mat=m["face"])
lp.rotate(face, rx=90, pivot=(0, 0, 0))
face.location = (0, -0.041, 0.19)
for i in range(12):
    a = math.radians(i * 30)
    lp.box(f"tick_{i}", (0.008, 0.004, 0.018), (0.1 * math.sin(a), -0.047, 0.19 + 0.1 * math.cos(a)), m["hand"], rot=(0, -i * 30, 0))
lp.box("hand_long", (0.01, 0.004, 0.09), (0, -0.05, 0.225), m["hand"])
lp.box("hand_short", (0.012, 0.004, 0.06), (0.022, -0.05, 0.205), m["hand"], rot=(0, -60, 0))
for sx in (-1, 1):
    bell = lp.ico(f"bell_{sx}", 0.06, (sx * 0.09, 0, 0.34), subdiv=2, mat=m["bell"], scale=(1, 1, 0.75))
    lp.rotate(bell, ry=sx * 25)
    leg = lp.box(f"leg_{sx}", (0.03, 0.03, 0.08), (sx * 0.09, 0, 0.04), m["leg"], bevel=0.006)
    lp.rotate(leg, ry=sx * 20)
lp.box("handle", (0.14, 0.02, 0.02), (0, 0, 0.36), m["leg"], bevel=0.006)
lp.export(lp.output_path())
