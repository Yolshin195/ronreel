"""Свалка идей: плата ESP32 с чипом, гребёнкой контактов, светодиодом и
торчащими проводами."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(pcb="#1C6B3A", chip="#1A1E29", pin="#C9CED8", red="#C8323E", yellow="#FFC75A", blue="#3550B0")
led = lp.material("led", (0.4, 0.6, 1.0), emission=(0.3, 0.6, 1.0), strength=10.0)
lp.box("pcb", (0.36, 0.2, 0.02), (0, 0, 0.01), m["pcb"], bevel=0.004)
lp.box("chip", (0.1, 0.1, 0.025), (0.04, 0, 0.032), m["chip"], bevel=0.004)
lp.box("shield", (0.07, 0.07, 0.006), (0.04, 0, 0.047), m["pin"])
for i in range(12):
    for sy in (-1, 1):
        lp.box(f"pin_{i}_{sy}", (0.012, 0.012, 0.03), (-0.15 + i * 0.027, sy * 0.088, 0.035), m["pin"])
lp.ico("led", 0.012, (-0.12, -0.05, 0.03), subdiv=1, mat=led)
for i, (mat, a, x) in enumerate(((m["red"], 70, -0.2), (m["yellow"], 60, -0.19), (m["blue"], -75, 0.2))):
    w = lp.cylinder(f"wire_{i}", 0.008, 0.3, 0.0, verts=6, mat=mat)
    lp.rotate(w, ry=a, rz=20 * (i - 1), pivot=(0, 0, 0))
    w.location = (x, 0.02 * (i - 1), 0.02)
lp.export(lp.output_path())
