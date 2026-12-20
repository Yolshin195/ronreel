"""Свалка идей: развёрнутый свиток-карта с пунктиром маршрута и крестиком."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(paper="#EBD9A8", roll="#D9C08A", path="#8A5A3C", mark="#C8323E")
lp.box("sheet", (0.46, 0.32, 0.008), (0, 0, 0.004), m["paper"])
for sx, r in ((-1, 0.05), (1, 0.04)):
    roll = lp.cylinder(f"roll_{sx}", r, 0.36, 0.0, verts=10, mat=m["roll"], bevel=0.004)
    lp.rotate(roll, rx=90, pivot=(0, 0, 0))
    roll.location = (sx * 0.24, 0, r)
pts = [(-0.15, -0.08), (-0.1, -0.02), (-0.04, 0.0), (0.02, -0.05), (0.07, 0.0), (0.1, 0.06)]
for i, (x, y) in enumerate(pts):
    lp.box(f"dash_{i}", (0.03, 0.01, 0.004), (x, y, 0.011), m["path"], rot=(0, 0, 30 * (i % 2)))
for a in (45, -45):
    lp.box(f"x_{a}", (0.08, 0.018, 0.006), (0.13, 0.08, 0.012), m["mark"], rot=(0, 0, a))
lp.export(lp.output_path())
