"""Свалка идей: толстая книга в твёрдой обложке с закладкой и эмблемой."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(cover="#8C1F2A", pages="#F2ECDC", gold="#E9B048", ribbon="#3550B0")
lp.box("cover_bottom", (0.36, 0.46, 0.02), (0, 0, 0.01), m["cover"], bevel=0.006, segments=2)
lp.box("pages", (0.33, 0.43, 0.12), (0.012, 0, 0.08), m["pages"], bevel=0.004)
lp.box("cover_top", (0.36, 0.46, 0.02), (0, 0, 0.15), m["cover"], bevel=0.006, segments=2)
lp.box("spine", (0.03, 0.46, 0.16), (-0.17, 0, 0.08), m["cover"], bevel=0.012, segments=2)
lp.box("emblem", (0.1, 0.1, 0.008), (0.02, 0, 0.162), m["gold"], rot=(0, 0, 45), bevel=0.003)
for y in (-0.15, 0.15):
    lp.box(f"band_{y}", (0.034, 0.02, 0.165), (-0.17, y, 0.08), m["gold"])
lp.box("ribbon", (0.025, 0.006, 0.12), (0.06, -0.232, 0.06), m["ribbon"], rot=(8, 0, 0))
lp.export(lp.output_path())
