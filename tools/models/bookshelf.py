"""Книжный стеллаж: каркас, четыре полки, книги разной высоты (часть
наклонена), коробка и маленькое растение. Лицом на -Y."""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lowpoly as lp

lp.reset_scene()

m = lp.palette(wood="#8A5A3C", wood_dark="#5E3B26", leaf="#3E8E5E", box="#D9C39A")
book_colors = ["#C8323E", "#3F66C8", "#FFB466", "#3E8E5E", "#E9DCC2", "#6C4E8C", "#2B3247"]
books = [lp.material(f"book_{i}", lp.hex_color(c)) for i, c in enumerate(book_colors)]

W, D, H, T = 1.0, 0.36, 2.0, 0.04
for sx in (-1, 1):
    lp.box(f"side_{sx}", (T, D, H), (sx * (W / 2 - T / 2), 0, H / 2), m["wood"], bevel=0.006)
lp.box("back", (W, 0.02, H), (0, D / 2 - 0.01, H / 2), m["wood_dark"])
shelves = [0.06, 0.55, 1.05, 1.55, H - T / 2]
for i, z in enumerate(shelves):
    lp.box(f"shelf_{i}", (W - 2 * T, D, T), (0, 0, z), m["wood"], bevel=0.005)

rnd = random.Random(11)
for s, z in enumerate(shelves[:-1]):
    x = -W / 2 + T + 0.01
    limit = W / 2 - T - (0.2 if s == 1 else 0.02)
    n = 0
    while x < limit - 0.05:
        w = rnd.uniform(0.035, 0.06)
        h = rnd.uniform(0.28, 0.42)
        mat = books[rnd.randrange(len(books))]
        b = lp.box(f"book_{s}_{n}", (w, rnd.uniform(0.22, 0.28), h), (x + w / 2, -0.02, z + T / 2 + h / 2), mat, bevel=0.003)
        if rnd.random() < 0.12 and x > -W / 2 + 0.2:
            lp.rotate(b, ry=14, pivot=(x + w, 0, z + T / 2))
            x += 0.05
        x += w + 0.004
        n += 1
        if rnd.random() < 0.08:
            x += 0.08
# коробка и растение на второй полке справа
lp.box("box", (0.16, 0.22, 0.14), (W / 2 - T - 0.1, -0.02, shelves[1] + T / 2 + 0.07), m["box"], bevel=0.006)
lp.cylinder("pot", 0.06, 0.09, shelves[2] + T / 2, verts=8, mat=m["wood_dark"], x=W / 2 - T - 0.1, r_top=0.07)
for i in range(6):
    lp.leaf(f"leaf_{i}", 0.16, 0.07, (W / 2 - T - 0.1, 0, shelves[2] + T / 2 + 0.09), i * 60, 40, m["leaf"])
lp.export(lp.output_path())
