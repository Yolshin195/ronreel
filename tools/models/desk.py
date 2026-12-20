"""Письменный стол: столешница с фаской, ножки, тумба с двумя ящиками.
Перед стола смотрит на -Y (в кадр). Ширина 1.6 м, высота 0.79 м."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(wood="#8A5A3C", wood_dark="#5E3B26", metal="#C9CED8")

lp.box("top", (1.6, 0.75, 0.06), (0, 0, 0.76), m["wood"], bevel=0.012, segments=2)
for sx in (-1, 1):
    for sy in (-1, 1):
        lp.box(f"leg_{sx}_{sy}", (0.06, 0.06, 0.73), (sx * 0.74, sy * 0.31, 0.365), m["wood_dark"], bevel=0.006)
# тумба справа с двумя ящиками
lp.box("drawers", (0.42, 0.62, 0.56), (0.5, 0.0, 0.45), m["wood"], bevel=0.01)
for i, z in enumerate((0.6, 0.33)):
    lp.box(f"drawer_{i}", (0.38, 0.02, 0.22), (0.5, -0.315, z), m["wood_dark"], bevel=0.006)
    lp.box(f"handle_{i}", (0.12, 0.025, 0.02), (0.5, -0.335, z + 0.04), m["metal"], bevel=0.004)
# перекладина между ножками сзади
lp.box("rail", (1.42, 0.03, 0.05), (0, 0.31, 0.2), m["wood_dark"])

lp.export(lp.output_path())
