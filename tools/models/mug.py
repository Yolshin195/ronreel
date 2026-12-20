"""Кружка с ручкой и кофе."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(mug="#FFB466", coffee="#3B2416")
lp.cylinder("cup", 0.045, 0.1, 0.0, verts=12, mat=m["mug"], r_top=0.05, bevel=0.004)
lp.cylinder("coffee", 0.044, 0.003, 0.088, verts=12, mat=m["coffee"])
lp.torus("handle", 0.03, 0.009, (0.055, 0, 0.05), m["mug"], rot=(90, 0, 0), major_seg=10, minor_seg=5)
lp.export(lp.output_path())
