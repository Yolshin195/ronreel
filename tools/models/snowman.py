"""Снеговик: три снежных кома, нос-морковка, угольки, шарф, ведро на
голове и руки-ветки. Смотрит на -Y."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()
m = lp.palette(snow="#EEF3FA", coal="#1A1E29", carrot="#F07A2A", scarf="#C8323E", bucket="#3550B0", twig="#5A3A22")

lp.ico("bottom", 0.42, (0, 0, 0.36), subdiv=2, mat=m["snow"], scale=(1, 1, 0.86))
lp.ico("middle", 0.31, (0, 0, 0.88), subdiv=2, mat=m["snow"], scale=(1, 1, 0.9))
lp.ico("head", 0.22, (0, 0, 1.28), subdiv=2, mat=m["snow"])
nose = lp.cylinder("nose", 0.045, 0.26, 0.0, verts=6, mat=m["carrot"], r_top=0.0)
lp.rotate(nose, rx=90, pivot=(0, 0, 0))
nose.location = (0, -0.3, 1.27)
for sx in (-1, 1):
    lp.ico(f"eye_{sx}", 0.028, (sx * 0.08, -0.19, 1.35), subdiv=1, mat=m["coal"])
for i, z in enumerate((0.98, 0.86, 0.72)):
    lp.ico(f"button_{i}", 0.03, (0, -0.3 + abs(z - 0.88) * 0.25, z), subdiv=1, mat=m["coal"])
for i in range(5):
    a = math.radians(-60 + i * 30)
    lp.ico(f"smile_{i}", 0.014, (0.09 * math.sin(a), -0.2, 1.22 - 0.03 * math.cos(a) + 0.03), subdiv=1, mat=m["coal"])
lp.torus("scarf", 0.2, 0.05, (0, 0, 1.1), m["scarf"], major_seg=14, minor_seg=6)
tail = lp.box("scarf_tail", (0.09, 0.03, 0.3), (0.12, -0.2, 0.95), m["scarf"], bevel=0.01)
lp.rotate(tail, ry=-12)
lp.cylinder("bucket", 0.17, 0.2, 1.44, verts=10, mat=m["bucket"], r_top=0.13, bevel=0.008)
bucket = [o for o in __import__("bpy").context.scene.objects if o.name == "bucket"][0]
lp.rotate(bucket, ry=-12, pivot=(0, 0, 1.46))
for sx in (-1, 1):
    arm = lp.cylinder(f"arm_{sx}", 0.018, 0.5, 0.0, verts=5, mat=m["twig"])
    lp.rotate(arm, ry=sx * 65, pivot=(0, 0, 0))
    arm.location = (sx * 0.27, 0, 0.95)
    finger = lp.cylinder(f"finger_{sx}", 0.012, 0.14, 0.0, verts=5, mat=m["twig"])
    lp.rotate(finger, ry=sx * 25, pivot=(0, 0, 0))
    finger.location = (sx * 0.55, 0, 1.08)
lp.export(lp.output_path())
