"""Подарок: коробка с крышкой, две ленты крест-накрест и бант.
Библиотека для gift_red.py, gift_green.py, gift_blue.py."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp


def build(paper, ribbon="#FFC75A"):
    lp.reset_scene()
    m = lp.palette(paper=paper, ribbon=ribbon)
    lp.box("box", (0.4, 0.4, 0.34), (0, 0, 0.17), m["paper"], bevel=0.01, segments=2)
    lp.box("lid", (0.43, 0.43, 0.08), (0, 0, 0.36), m["paper"], bevel=0.012, segments=2)
    lp.box("band_x", (0.44, 0.07, 0.405), (0, 0, 0.2), m["ribbon"])
    lp.box("band_y", (0.07, 0.44, 0.405), (0, 0, 0.2), m["ribbon"])
    for side in (-1, 1):
        lp.torus(f"loop_{side}", 0.06, 0.018, (side * 0.06, 0, 0.44), m["ribbon"], rot=(90, side * 35, 0), major_seg=10, minor_seg=5)
    lp.ico("knot", 0.03, (0, 0, 0.42), subdiv=1, mat=m["ribbon"])
    lp.export(lp.output_path())
