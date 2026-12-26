"""Собрать деревню: рисованный лист, дома и вещи.    python3 tools/village/build.py [имена через запятую]
Нужны bpy, scipy, Pillow. Получается assets/homes/village/: sheet.jpg, village.glb (узлы: модель и модель_lo) и
assets/homes/shells/village_cottage.glb, village_tavern.glb (дома, куда можно зайти); числа — в tools/village/models.json,
из них tools/world/build.py расставляет деревню по карте."""
import sys, os, json, time, bpy
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import numpy as np, mesh, parts, houses, props
from PIL import Image
from mesh import *
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "../../assets/homes"); V_ = OUT + "/village"; os.makedirs(V_, exist_ok=True); os.makedirs(OUT + "/shells", exist_ok=True)
SHEET = V_ + "/sheet.jpg"
if not os.path.exists(SHEET): import paint; Image.fromarray(paint.sheet()).save(SHEET, quality=91, subsampling=0)
px = np.asarray(Image.open(SHEET)).astype(float) / 255; lin_ = lambda x: np.where(x <= .04045, x / 12.92, ((x + .055) / 1.055)**2.4)
for k, (y, h) in ROWS.items(): mesh.AVG[k] = lin_(px[y + 4:y + h - 4]).mean((0, 1)) / GAIN
def make(name, f, seed):
    """Рецепт дважды: подробно и издали. Возвращает узлы и коробки."""
    out = []; 
    for lod in (False, True):
        mesh.LOD = lod; mesh.NODES.clear(); mesh.R.seed(seed); parts.SOLID.clear(); houses.LAMPS.clear(); houses.SEATS.clear(); f(); n = list(mesh.NODES.values()); box = list(parts.SOLID)
        if not lod: keep = (box, list(houses.LAMPS), list(houses.SEATS)); 
        shade(rays=9 if lod else 14, dist=.7, power=.72)
        if lod:                                             # издали всё одним узлом
            n[0].buf = [e for q in n for e in q.buf]; n = n[:1]; n[0].name += "_lo"
        out += n
    return out, keep
H, P_ = houses, props
MODELS = dict(smithy=H.smithy, izba=H.izba, izba_b=lambda: H.izba("izba_b", 1, "thatch"), workshop=H.workshop, tower=H.tower, cabin=H.cabin, mill=H.mill, mill_wheel=H.mill_wheel, hayshed=H.hayshed, fence=P_.fence, gate_arch=P_.gate_arch, lantern_post=P_.lantern_post, bridge=P_.bridge, signpost=P_.signpost, wagon=P_.wagon, cart=P_.cart, well=P_.well, palisade=P_.palisade, dummy=P_.dummy, garden=P_.garden, boulder=P_.boulder, fern=P_.fern, mushrooms=P_.mushrooms, flowers=P_.flowers, wheat=P_.wheat, haystack=P_.bales, log_seat=P_.log_seat, woodpile=P_.woodpile, goods=P_.goods, market=P_.stall, tent=P_.tent, cat=P_.cat, garland=P_.garland, stepping=P_.stepping)
for t in P_.TREES: MODELS[t[0]] = lambda t=t: P_.big_tree(*t)
MODELS['great_wheel'] = P_.great_wheel
SHELLS = dict(village_cottage=H.cottage, village_tavern=H.tavern)
if __name__ == "__main__":
    t0 = time.time(); want = [w for w in (sys.argv[1].split(",") if len(sys.argv) > 1 and sys.argv[1] != "all" else []) if w]; J = {}; nodes = []; r3 = lambda t: [round(float(x), 3) for x in t]
    for i, (name, f) in enumerate(MODELS.items()):
        if want and name not in want: continue
        n, (box, lamps, _) = make(name, f, 20 + i); nodes += n; J[name] = dict(boxes=[(r3(c), r3(s), round(a, 1)) for c, s, a in box], lamps=[(r3(p), c, w, g, s) for p, c, w, g, s in lamps])
    if nodes: S_ = write(V_ + ("/village.glb" if not want else "/try.glb"), "sheet.jpg", nodes); [J[k].update(tris=S_[k], far=S_.get(k + "_lo", 0)) for k in J]
    for i, (name, f) in enumerate(SHELLS.items()):
        if want and name not in want: continue
        n, (box, lamps, seats) = make(name, f, 90 + i); d = [q for q in n if q.name == "door"]; J[name] = dict(boxes=[(r3(c), r3(s), round(a, 1)) for c, s, a in box], lamps=[(r3(p), c, w, g, s) for p, c, w, g, s in lamps], seats=[(k, l, q, r3(a), r3(e), y, p, r3(x), g) for k, l, q, a, e, y, p, x, g in seats], hinge=r3(d[0].at), door=r3(np.ptp(np.vstack([e[1] for e in d[0].buf if e[0] == "paint"]), 0)))
        write(f"{OUT}/shells/{name}.glb", "../village/sheet.jpg", [q for q in n if not q.name.endswith("_lo")]); write(f"{OUT}/shells/{name}_far.glb", "../village/sheet.jpg", [q for q in n if q.name.endswith("_lo")])
    if not want: json.dump(J, open(HERE + "/models.json", "w"), ensure_ascii=False, indent=0)
    print("%.0f с" % (time.time() - t0))
