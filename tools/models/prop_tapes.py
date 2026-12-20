"""Свалка идей: стопка видеокассет с наклейками и окошками."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(case="#1A1E29", label="#F2ECDC", reel="#3A3F4D", stripe_a="#C8323E", stripe_b="#3550B0", stripe_c="#FFB466")
stripes = [m["stripe_a"], m["stripe_b"], m["stripe_c"]]
for i in range(3):
    z = 0.025 + 0.052 * i
    parts = [
        lp.box(f"case_{i}", (0.3, 0.19, 0.05), (0, 0, z), m["case"], bevel=0.006),
        lp.box(f"label_{i}", (0.2, 0.004, 0.034), (0, -0.096, z), m["label"]),
        lp.box(f"stripe_{i}", (0.2, 0.005, 0.008), (0, -0.098, z + 0.01), stripes[i]),
        lp.box(f"window_{i}", (0.12, 0.05, 0.004), (0, 0.02, z + 0.026), m["reel"]),
    ]
    for p in parts:
        lp.rotate(p, rz=-12 + 9 * i, pivot=(0, 0, 0))
        p.location.x += 0.01 * i
lp.export(lp.output_path())
