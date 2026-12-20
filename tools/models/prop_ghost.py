"""Свалка идей: маленький призрак с волнистым подолом и глазками."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(eye="#14161F", blush="#F2A3B3")
sheet = lp.material("ghost", (0.95, 0.97, 1.0), emission=(0.55, 0.62, 0.8), strength=0.6)
lp.ico("head", 0.13, (0, 0, 0.33), subdiv=2, mat=sheet)
lp.cylinder("body", 0.13, 0.2, 0.08, verts=12, mat=sheet, r_top=0.13)
for i in range(6):
    a = math.radians(i * 60 + 30)
    lp.ico(f"hem_{i}", 0.05, (0.1 * math.cos(a), 0.1 * math.sin(a), 0.07), subdiv=1, mat=sheet)
for sx in (-1, 1):
    lp.ico(f"eye_{sx}", 0.022, (sx * 0.045, -0.115, 0.35), subdiv=1, mat=m["eye"], scale=(1, 0.6, 1.3))
    lp.ico(f"blush_{sx}", 0.018, (sx * 0.08, -0.105, 0.3), subdiv=1, mat=m["blush"], scale=(1, 0.4, 0.6))
lp.ico("mouth", 0.016, (0, -0.12, 0.3), subdiv=1, mat=m["eye"], scale=(1, 0.6, 1.2))
lp.export(lp.output_path())
