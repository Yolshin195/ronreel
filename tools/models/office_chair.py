"""Офисное кресло: пятилучевая крестовина с колёсиками, газлифт, сиденье,
спинка и подлокотники. Сиденье смотрит на -Y."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(frame="#1A1E29", fabric="#3E4A6B", wheel="#0E1016")

for i in range(5):
    a = math.radians(90 + i * 72)
    leg = lp.box(f"leg_{i}", (0.3, 0.05, 0.035), (0.15, 0, 0.07), m["frame"], bevel=0.008)
    lp.rotate(leg, rz=math.degrees(a), pivot=(0, 0, 0.07))
    lp.ico(f"wheel_{i}", 0.035, (0.29 * math.cos(a), 0.29 * math.sin(a), 0.035), subdiv=1, mat=m["wheel"])
lp.cylinder("gas", 0.03, 0.32, 0.07, verts=8, mat=m["frame"])
lp.box("seat", (0.52, 0.5, 0.09), (0, 0, 0.44), m["fabric"], bevel=0.03, segments=3)
lp.box("back_post", (0.06, 0.04, 0.32), (0, 0.27, 0.6), m["frame"], bevel=0.01)
back = lp.box("back", (0.48, 0.08, 0.5), (0, 0.29, 0.92), m["fabric"], bevel=0.035, segments=3)
lp.rotate(back, rx=-8, pivot=(0, 0.27, 0.66))
for sx in (-1, 1):
    lp.box(f"arm_post_{sx}", (0.03, 0.03, 0.2), (sx * 0.27, 0.03, 0.57), m["frame"])
    lp.box(f"arm_{sx}", (0.06, 0.3, 0.03), (sx * 0.27, 0.0, 0.68), m["frame"], bevel=0.01, segments=2)
lp.export(lp.output_path())
