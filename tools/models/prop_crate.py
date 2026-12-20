"""Свалка идей: картонная коробка с приоткрытыми клапанами и скотчем."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(card="#C9A06A", card_dark="#A9824F", tape="#E8DCC0")
lp.box("box", (0.36, 0.36, 0.3), (0, 0, 0.15), m["card"], bevel=0.006)
for sy in (-1, 1):
    flap = lp.box(f"flap_{sy}", (0.36, 0.17, 0.006), (0, sy * 0.09, 0.3), m["card_dark"])
    lp.rotate(flap, rx=sy * -25, pivot=(0, sy * 0.18, 0.3))
lp.box("tape", (0.37, 0.06, 0.004), (0, -0.181, 0.22), m["tape"], rot=(90, 0, 0))
lp.box("label", (0.12, 0.004, 0.07), (0.08, -0.182, 0.12), m["tape"])
lp.export(lp.output_path())
