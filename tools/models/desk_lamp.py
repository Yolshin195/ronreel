"""Настольная лампа: основание, два колена, абажур с горящей лампочкой."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(metal="#2B3247", shade="#FFB466")
bulb = lp.material("bulb", (1.0, 0.9, 0.7), emission=(1.0, 0.8, 0.5), strength=12.0)
inner = lp.material("shade_inner", (1.0, 0.85, 0.6), emission=(1.0, 0.7, 0.4), strength=3.0)

lp.cylinder("base", 0.09, 0.025, 0.0, verts=16, mat=m["metal"], bevel=0.008, segments=2)
lower = lp.cylinder("arm_low", 0.012, 0.26, 0.025, verts=6, mat=m["metal"])
lp.rotate(lower, ry=20, pivot=(0, 0, 0.025))
lp.ico("joint", 0.022, (0.089, 0, 0.27), subdiv=1, mat=m["metal"])
upper = lp.cylinder("arm_high", 0.012, 0.22, 0.27, verts=6, mat=m["metal"], x=0.089)
lp.rotate(upper, ry=55, pivot=(0.089, 0, 0.27))
# абажур: узкий конец у конца рычага, раструб смотрит вниз и вперёд-влево
end = (0.089 + 0.22 * math.sin(math.radians(55)), 0, 0.27 + 0.22 * math.cos(math.radians(55)))
tilt = 40
apex = (0.11 * math.sin(math.radians(tilt)), 0, 0.11 * math.cos(math.radians(tilt)))
origin = (end[0] - apex[0], 0, end[2] - apex[2])
shade = lp.cylinder("shade", 0.1, 0.11, 0.0, verts=12, mat=m["shade"], r_top=0.035, bevel=0.005)
inside = lp.cylinder("shade_in", 0.092, 0.005, 0.0, verts=12, mat=inner)
glow = lp.ico("bulb", 0.035, (0, 0, 0.03), subdiv=1, mat=bulb)
for o in (shade, inside, glow):
    lp.rotate(o, ry=tilt, pivot=(0, 0, 0))
    o.location.x += origin[0]
    o.location.z += origin[2]
lp.ico("joint_top", 0.02, end, subdiv=1, mat=m["metal"])

lp.export(lp.output_path())
