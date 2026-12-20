"""Новогодняя ёлка: четыре яруса с неровным краем и снежными шапками,
ствол, звезда, шары и светящиеся огоньки гирлянды.

blender -b --python tools/models/xmas_tree.py -- assets/models/xmas_tree.glb
"""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

pine_dark = lp.material("pine_dark", lp.hex_color("#17583E"))
pine = lp.material("pine", lp.hex_color("#1E6B4C"))
pine_light = lp.material("pine_light", lp.hex_color("#2E8A5E"))
snow = lp.material("snow", lp.hex_color("#EEF3FA"), roughness=0.9)
wood = lp.material("wood", lp.hex_color("#5A3A22"))
gold = lp.material("gold", lp.hex_color("#FFC75A"), roughness=0.35, metallic=0.6,
                   emission=lp.hex_color("#FFB13B"), strength=6.0)
balls = [
    lp.material("ball_red", lp.hex_color("#C8323E"), roughness=0.3, metallic=0.3),
    lp.material("ball_gold", lp.hex_color("#E9B048"), roughness=0.3, metallic=0.5),
    lp.material("ball_blue", lp.hex_color("#3550B0"), roughness=0.3, metallic=0.3),
]
bulbs = [
    lp.material("bulb_warm", (1.0, 0.85, 0.5), emission=(1.0, 0.75, 0.35), strength=8.0),
    lp.material("bulb_red", (1.0, 0.45, 0.45), emission=(1.0, 0.25, 0.25), strength=8.0),
    lp.material("bulb_cyan", (0.6, 0.95, 1.0), emission=(0.35, 0.85, 1.0), strength=8.0),
]

rnd = random.Random(7)

# Ствол.
lp.cylinder("trunk", 0.16, 0.5, 0.0, verts=7, mat=wood, bevel=0.02)

# Ярусы: (радиус низа, высота, z низа), снизу вверх. Каждый ярус чуть
# повёрнут, чтобы неровные края не совпадали.
tiers = [(1.05, 1.0, 0.35), (0.85, 0.9, 0.95), (0.65, 0.8, 1.5), (0.42, 0.7, 2.0)]
mats = [pine_dark, pine, pine, pine_light]
for i, ((r, h, z), m) in enumerate(zip(tiers, mats)):
    rot = i * 0.35
    # Край с зубцами — кончики веток.
    lp.cone(f"tier_{i}", r, 0.02, h, z, verts=14, mat=m, bevel=0.012, jag=0.05, seed=i, rot=rot, teeth=0.16)
    # Снег на «плечах» яруса: полоса поверх ветвей с неровным краем-сосульками.
    t0, t1 = 0.24, 0.52
    lp.cone(f"snow_{i}", r * (1 - t0) * 1.05, r * (1 - t1) * 1.05, h * (t1 - t0), z + h * t0, verts=14,
            mat=snow, bevel=0.008, jag=0.06, seed=10 + i, rot=rot + 0.22, teeth=0.1)

# Звезда на макушке.
top = tiers[-1][2] + tiers[-1][1]
lp.star("star", 0.2, 0.09, 0.07, (0, 0, top + 0.12), gold)

# Шары: по ярусам, на поверхности чуть снаружи.
for i, (r, h, z) in enumerate(tiers):
    n = 6 - i
    for k in range(n):
        a = k * 2 * math.pi / n + i * 0.7 + rnd.uniform(-0.2, 0.2)
        p = lp.on_cone(r, 0.02, h, z, 0.12, a, out=0.02)
        lp.ico(f"ball_{i}_{k}", 0.075, p, subdiv=2, mat=balls[(i + k) % 3])

# Гирлянда: огоньки по спирали снизу вверх.
steps = 34
for s in range(steps):
    t_all = s / (steps - 1)
    # по какому ярусу идём
    i = min(int(t_all * len(tiers)), len(tiers) - 1)
    r, h, z = tiers[i]
    local = t_all * len(tiers) - i
    a = t_all * 4.5 * 2 * math.pi
    p = lp.on_cone(r, 0.02, h, z, 0.3 + 0.5 * local, a, out=0.025)
    lp.ico(f"bulb_{s}", 0.035, p, subdiv=1, mat=bulbs[s % 3])

lp.export(lp.output_path())
