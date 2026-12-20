"""Комнатное растение: глиняный горшок с ободком, земля, пучок листьев."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(pot="#C8673F", pot_rim="#A9532F", soil="#3B2A20", leaf="#3E8E5E", leaf_light="#5BAA6E", stem="#2F6B45")

lp.cylinder("pot", 0.2, 0.36, 0.0, verts=10, mat=m["pot"], r_top=0.24, bevel=0.01)
lp.cylinder("rim", 0.26, 0.07, 0.33, verts=10, mat=m["pot_rim"], bevel=0.01)
lp.cylinder("soil", 0.23, 0.02, 0.37, verts=10, mat=m["soil"])
rnd = random.Random(5)
for i in range(11):
    yaw = i * 360 / 11 + rnd.uniform(-12, 12)
    pitch = rnd.uniform(25, 70)
    length = rnd.uniform(0.45, 0.75)
    mat = m["leaf"] if i % 2 else m["leaf_light"]
    lp.leaf(f"leaf_{i}", length, length * 0.42, (0, 0, 0.38), yaw, pitch, mat)
# центральные молодые листья смотрят вверх
for i in range(3):
    lp.leaf(f"young_{i}", 0.5, 0.18, (0, 0, 0.38), i * 120 + 30, 78, m["leaf_light"])
lp.export(lp.output_path())
