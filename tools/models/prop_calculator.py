"""Свалка идей: калькулятор с экраном и кнопками, рядом монеты."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(body="#2B3247", key="#D9DEE8", key_op="#FFB466", coin="#E9B048")
lcd = lp.material("lcd", (0.55, 0.85, 0.55), emission=(0.35, 0.9, 0.45), strength=1.5)
lp.box("body", (0.3, 0.4, 0.06), (0, 0, 0.03), m["body"], bevel=0.012, segments=2)
lp.box("lcd", (0.24, 0.08, 0.012), (0, 0.13, 0.066), lcd, bevel=0.003)
for i in range(4):
    for k in range(4):
        mat = m["key_op"] if i == 3 else m["key"]
        lp.box(f"key_{i}_{k}", (0.05, 0.045, 0.02), (-0.09 + 0.06 * i, 0.04 - 0.06 * k, 0.07), mat, bevel=0.006, segments=2)
for i, (x, y, z) in enumerate([(0.25, -0.1, 0.0), (0.26, -0.09, 0.02), (0.3, 0.05, 0.0)]):
    lp.cylinder(f"coin_{i}", 0.05, 0.018, z, verts=12, mat=m["coin"], x=x, y=y, bevel=0.004)
lp.export(lp.output_path())
