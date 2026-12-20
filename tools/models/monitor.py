"""Монитор: подставка, ножка, рамка и светящийся экран с «кодом»."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(plastic="#1A1E29", plastic_light="#2B3247")
screen = lp.material("screen", lp.hex_color("#1E5C6E"), emission=lp.hex_color("#3FB6D3"), strength=1.6)
code = [
    lp.material("code_a", (0.6, 0.95, 0.8), emission=(0.45, 1.0, 0.7), strength=3.0),
    lp.material("code_b", (1.0, 0.8, 0.45), emission=(1.0, 0.7, 0.35), strength=3.0),
    lp.material("code_c", (0.85, 0.75, 1.0), emission=(0.7, 0.6, 1.0), strength=3.0),
]

lp.box("base", (0.26, 0.18, 0.02), (0, 0.02, 0.01), m["plastic_light"], bevel=0.006, segments=2)
lp.box("neck", (0.05, 0.04, 0.24), (0, 0.04, 0.13), m["plastic_light"], bevel=0.008)
lp.box("bezel", (0.8, 0.04, 0.48), (0, 0.0, 0.44), m["plastic"], bevel=0.012, segments=2)
lp.box("screen", (0.74, 0.005, 0.42), (0, -0.021, 0.44), screen)
# строки «кода» с отступами
rnd = random.Random(3)
for i in range(7):
    indent = [0, 1, 2, 2, 1, 2, 0][i] * 0.04
    w = rnd.uniform(0.12, 0.34)
    x0 = -0.33 + indent
    lp.box(f"line_{i}", (w, 0.004, 0.022), (x0 + w / 2, -0.025, 0.61 - i * 0.05), code[i % 3])

lp.export(lp.output_path())
