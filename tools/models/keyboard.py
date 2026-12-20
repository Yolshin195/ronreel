"""Клавиатура: корпус и ряды клавиш."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(plastic="#2B3247", key="#D9DEE8", key_accent="#FFB466")
lp.box("body", (0.44, 0.15, 0.022), (0, 0, 0.011), m["plastic"], bevel=0.006, segments=2)
for row in range(4):
    n = 12 if row < 3 else 7
    w = 0.026
    for k in range(n):
        x = -0.185 + k * 0.034 if row < 3 else -0.1 + k * 0.034
        size = (w, 0.024, 0.012) if not (row == 3 and k == 3) else (0.12, 0.024, 0.012)
        if row == 3 and k > 3:
            x += 0.09
        mat = m["key_accent"] if (row, k) == (2, 11) else m["key"]
        lp.box(f"key_{row}_{k}", size, (x, -0.045 + row * 0.03 - 0.0, 0.028), mat, bevel=0.003)
lp.export(lp.output_path())
