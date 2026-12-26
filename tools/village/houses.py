"""Дома деревни по картинкам: таверна в два этажа, домик под соломой, кузница, фахверковая изба, мастерская с круглой
крышей, башенка с лебёдкой, мельница, дощатый дом, навес с сеном. Фасад на -y, пол первого этажа — сколько ступеней."""
from parts import *
def frame_wall(M, u0, u1, v0, v1, holes=(), mid=None, posts=(), braces=(), top=None, t=.80, w=.17, sill=True):
    """Фахверк: побелка, стойки, пояс, раскосы."""
    daub(M, u0, u1, v0, v1, holes, top=top, t=t)
    for u in (u0 + w / 2, u1 - w / 2, *posts): bar(M, (u, v0), (u, (top(u) - .02) if top else v1), w)
    if sill: bar(M, (u0, v0 + w / 2), (u1, v0 + w / 2), w, .045)
    if not top: bar(M, (u0, v1 - w / 2), (u1, v1 - w / 2), w, .045)
    if mid: 
        for a, b in mid: bar(M, a, b, .13, .03)
    for a, b, bow in braces: curve(M, a, b, bow)
def corner(x, y, z0, z1, s=.22):
    log((x, y, z0), (x, y, z1), s, s, "brown", 1.15, up=(0, 1, 0), c=.02)
def rafters(x, w, z, h, ov, y0=0, n=6, s=1):
    """Концы стропил под свесом."""
    pass
def fronton(M, half, z, h, wins=(), kind="beams", t=.80):
    """Фронтон с раскосами: M — рамка стены, половина ширины, низ, высота."""
    top = lambda u: z + h * (1 - abs(u) / half); holes = [(u - w / 2, u + w / 2, a, b) for u, w, a, b in wins]
    if kind == "planks":
        n = 1 if lod() else round(2 * half / .2)
        if lod(): daub(M, -half, half, z, z + h, [], "oak", 1., top=top)
        else:
            for i in range(n): a, b = -half + 2 * half * i / n, -half + 2 * half * (i + 1) / n; prism([(a, z), (b, z), (b, max(z + .01, top(b))), (a, max(z + .01, top(a)))], .035, M, "oak", np.ones(3) * U(.82, 1.05) * tint(), .008, grain=1, hull=False, w0=-.02) if not any(h_[0] < (a + b) / 2 < h_[1] for h_ in holes) else [prism(rect(a, b, lo, hi) if hi < 90 else [(a, lo), (b, lo), (b, top(b)), (a, top(a))], .035, M, "oak", np.ones(3) * U(.82, 1.05), .008, grain=1, hull=False, w0=-.02) for h_ in holes if h_[0] < (a + b) / 2 < h_[1] for lo, hi in ((z, h_[2]), (h_[3], 99))]
    else:
        daub(M, -half, half, z, z + h, holes, top=top, t=t)
        bar(M, (0, (wins[0][3] + .1) if wins else z), (0, z + h - .1), .15)
        for s in (-1, 1): curve(M, (s * half * .22, z + .05), (s * half * .62, z + h * .36), s * -.14); bar(M, (s * half * .50, z), (s * half * .50, z + h * .48), .13)
    bar(M, (-half, z + .02), (half, z + .02), .2, .06, 1.2)
def shell_wall(M, u0, u1, v0, v1, holes, th=.22, row="plaster", t=.74):
    """Внутренняя сторона стены и откосы проёмов."""
    if lod(): return
    I = inner(M, th); h = [(-b, -a, c, d) for a, b, c, d in holes]; daub(I, -u1, -u0, v0, v1, h, row, t)
    for a, b, c, d in holes:
        for p in ([(a, c), (a, d)], [(b, d), (b, c)], [(a, d), (b, d)], [(b, c), (a, c)]): q = [(*p[0], 0), (*p[1], 0), (*p[1], -th), (*p[0], -th)]; X = Tex("brown", th); flat([(ap(M, q)[::-1], X.at([0, 1, 1, 0], [0, 0, th, th])[::-1], np.ones(3) * .9)], "paint", False)
def floor(x0, x1, y0, y1, z, t=.9, row="oak"):
    if lod(): return
    n = round((y1 - y0) / .24); G = []
    for i in range(n):
        a, b = y0 + (y1 - y0) * i / n, y0 + (y1 - y0) * (i + 1) / n - .008; c = sorted([x0, x1, x0 + (x1 - x0) * U(.25, .75)])
        for p, q in zip(c, c[1:]): X = Tex(row, b - a); G.append((np.array([(p, a, z), (q - .008, a, z), (q - .008, b, z), (p, b, z)]), X.at([0, q - p, q - p, 0], [0, 0, b - a, b - a]), np.ones(3) * t * U(.82, 1.12) * tint()))
    G.append((np.array([(x0, y0, z - .01), (x1, y0, z - .01), (x1, y1, z - .01), (x0, y1, z - .01)]), Tex(row).at(np.zeros(4), np.zeros(4)), np.array(INK) * .6)); flat(G, "paint", False)
def ceiling(x0, x1, y0, y1, z, beams=5, t=.9):
    if lod(): return
    X = Tex("oak", .5); n = round((x1 - x0) / .5); G = []
    for i in range(n): a, b = x0 + (x1 - x0) * i / n, x0 + (x1 - x0) * (i + 1) / n - .01; G.append((np.array([(a, y0, z), (a, y1, z), (b, y1, z), (b, y0, z)]), X.at([0, y1 - y0, y1 - y0, 0], [0, 0, .5, .5]), np.ones(3) * t * U(.85, 1.1)))
    flat(G, "paint", False)
    for i in range(beams): x = x0 + (x1 - x0) * (i + .5) / beams; cbox((.18, y1 - y0, .2), (x, (y0 + y1) / 2, z - .1), "brown", 1.15, c=.02, hull=False)
def hearth(x, y, z, face, w=1.7, d=.75, h=2.9):
    """Очаг у стены: кладка, балка, огонь. face — куда смотрит (угол, град)."""
    A = rotz(face); T = lambda p: A @ np.asarray(p, float) + V(x, y, 0); 
    def sb(x0, x1, y0, y1, z0, z1, t=1.):
        for M, L in ((frame(T(((x0 + x1) / 2, y0, 0)), A[:, 0], (0, 0, 1)), x1 - x0), (frame(T((x1, (y0 + y1) / 2, 0)), A[:, 1], (0, 0, 1)), y1 - y0), (frame(T((x0, (y0 + y1) / 2, 0)), -A[:, 1], (0, 0, 1)), y1 - y0)): stones(M, -L / 2, L / 2, z0, z1, t=t)
        flat([(np.array([T((x0, y0, z1)), T((x1, y0, z1)), T((x1, y1, z1)), T((x0, y1, z1))]), Tex("mason", .3).at([0, .5, .5, 0], [0, 0, .3, .3]), np.ones(3) * t)], "paint", False)
    sb(-w / 2, -w / 2 + .32, -d, 0, z, z + 1.25); sb(w / 2 - .32, w / 2, -d, 0, z, z + 1.25); sb(-w / 2 + .1, w / 2 - .1, -d + .15, 0, z + 1.35, z + h); sb(-w / 2, w / 2, -d - .3, 0, z - .1, z + .08, 1.1)
    with outline(.012): cbox((w + .24, d + .12, .2), T((0, -d / 2, z + 1.33)), "brown", 1.2, rot=A, c=.02)
    colour([([T((-w / 2 + .3, -.05, z)), T((w / 2 - .3, -.05, z)), T((w / 2 - .3, -.05, z + 1.3)), T((-w / 2 + .3, -.05, z + 1.3))], np.array([.03, .02, .018]))])
    for k in range(3): p, q = T((-.36, -d * .5 + .12 * k, z + .15 + .05 * k)), T((.36, -d * .5 + .1 * (k % 2), z + .16 + .07 * k)); tube([p, q], .065, "brown", 7, .6)
    flames(T((0, -d * .5, z + .16)), .62)
def flames(p, s=1., n=7):
    p = np.asarray(p, float)
    for i in range(n):
        a = i * 2.4; r = .22 * s * (i / n)**.5; h = s * U(.5, 1.) * (1 - .5 * i / n); q = p + V(r * math.cos(a), r * math.sin(a), 0); w = .13 * s * U(.8, 1.2); k = [q + V(w * math.cos(x), w * math.sin(x), h * .22) for x in np.arange(5) * 1.2566]; tip = q + V(U(-.05, .05), U(-.05, .05), h); G = []
        for j in range(5): G += [([q, k[(j + 1) % 5], k[j]], np.array([1, .62, .16])), ([k[j], k[(j + 1) % 5], tip], np.array([1, .30, .05]))]
        colour(G, "fire")
def table(x, y, z, l=1.6, w=.8, yaw=0, h=.76, bench=True):
    A = rotz(yaw); P = lambda a, b, c: A @ V(a, b, c) + V(x, y, z)
    with outline(.010):
        for k in (-1, 0, 1): cbox((l, w / 3 - .01, .055), P(0, k * w / 3, h - .03), "oak", U(.85, 1.), rot=A, c=.01)
        for s in (-1, 1): cbox((.10, w * .8, .10), P(s * l * .36, 0, h - .1), "brown", 1.1, rot=A); cbox((.12, .12, h - .1), P(s * l * .36, 0, (h - .1) / 2), "brown", 1.1, rot=A); cbox((.12, w * .7, .09), P(s * l * .36, 0, .05), "brown", 1.1, rot=A)
        if bench:
            for s in (-1, 1): cbox((l, .28, .05), P(0, s * (w / 2 + .32), .44), "oak", U(.85, 1.), rot=A, c=.01); [cbox((.07, .24, .42), P(q * l * .38, s * (w / 2 + .32), .21), "brown", 1.1, rot=A) for q in (-1, 1)]
def mug(p, t=1.): x, y, z = p; lathe([(.05, 0), (.055, .13)], frame(p, (1, 0, 0), (0, 1, 0)), 8, "brown", 1.2 * t); lathe([(.052, .125), (.052, .14)], frame(p, (1, 0, 0), (0, 1, 0)), 8, "canvas", 1.); tube([(x + .05, y, z + .03), (x + .10, y, z + .05), (x + .10, y, z + .09), (x + .05, y, z + .11)], .010, "brown", 5)
def barrel(x, y, z=0, s=1., lying=None, lid=True):
    """Бочка: клёпки, обручи. lying — угол, если лежит."""
    M = frame((x, y, z), (1, 0, 0), (0, 1, 0)) if lying is None else frame((x, y, z + .30 * s), (0, 0, 1), (-math.sin(lying), math.cos(lying), 0)); R_ = lambda h: (.25 + .065 * math.sin(math.pi * min(1, max(0, h / .84)))) * s
    if lying is not None: M[:3, 3] -= M[:3, 2] * .42 * s
    hs = np.linspace(0, .84, 6)
    if lod(): lathe([(R_(h), h * s) for h in (0, .42, .84)], M, 24, "brown", 1.1); return
    with outline(.012): lathe([(R_(h), h * s) for h in hs], M, 14, "oak", .86, .5)
    for h in (.07, .27, .56, .76): lathe([(R_(h) + .012 * s, (h - .028) * s), (R_(h) + .014 * s, (h + .028) * s)], M, 14, "iron", .95, cap=False, hull=False)
    e = R_(.84); a = np.arange(14) * 2 * math.pi / 14; flat([(ap(M, np.c_[e * .9 * np.cos(a), e * .9 * np.sin(a), np.full(14, .842 * s)]), Tex("oak", .5).at(e * np.cos(a) + e, e * np.sin(a) + e), np.ones(3) * .8)], "paint", False)
def crate(x, y, z=0, s=.6, yaw=0, h=None):
    A = rotz(yaw); h = h or s; P = lambda a, b, c: A @ V(a, b, c) + V(x, y, z)
    with outline(.011): cbox((s - .04, s - .04, h - .03), P(0, 0, h / 2), "oak", U(.85, 1.), rot=A)
    if lod(): return
    for a in (-1, 1):
        for b in (-1, 1): cbox((.07, .07, h), P(a * (s / 2 - .035), b * (s / 2 - .035), h / 2), "brown", 1.3, rot=A, hull=False)
    for k in range(4): B = A @ rotz(90 * k); [cbox((s - .06, .03, .075), B @ V(0, -s / 2 + .01, q) + V(x, y, z), "brown", 1.3, rot=B, hull=False) for q in (.06, h - .05)]; beam(B @ V(-s / 2 + .08, -s / 2 + .012, .1) + V(x, y, z), B @ V(s / 2 - .08, -s / 2 + .012, h - .1) + V(x, y, z), .06, .02, "brown", 1.2, up=B @ V(0, -1, 0), c=0, hull=False)
def sack(x, y, z=0, s=1., t=1.): ball((x, y, z + .20 * s), .27 * s, "canvas", .78 * t, 2, (1, .85, .82), .03, power=2.6); lod() or lathe([(.05 * s, 0), (.09 * s, .07 * s)], frame((x, y, z + .40 * s), (1, 0, 0), (0, 1, 0)), 7, "canvas", .8 * t)
def dormer(P, L, x, s, w=1.5, h=1.15, zf=0., roofrow="roof"):
    """Слуховое окно на скате: s — где подоконник по скату. Возвращает вырез для дранки."""
    a = P(x, s); y0, z0 = a[1], a[2]; side = -1 if y0 < 0 else 1; M = frame((x, y0 + side * .02, z0), (-side, 0, 0), (0, 0, 1)); H = h; q = w / 2; rise = .62 * q * 1.5; tp = lambda u: H + rise * (1 - abs(u) / q)
    daub(M, -q, q, -.05, H + rise, [(-.33, .33, .28, H - .02)], top=tp); window(M, 0, .66, .28, H - .02, cross=(1, 1))
    for u in (-q + .07, q - .07): bar(M, (u, 0), (u, H), .14)
    bar(M, (-q, H), (q, H), .13); bar(M, (0, H), (0, H + rise - .06), .10); bar(M, (-q, .1), (q, .1), .13)
    slope = (P(x, s) - P(x, s - 1.)); dz = -slope[2]; dy = abs(slope[1]); back = lambda z: y0 - side * z / max(dz / dy, .3)
    for e in (-1, 1):
        p = [(x + e * q, y0, z0), (x + e * q, y0, z0 + H), (x + e * q, back(H), z0 + H)]; X = Tex("plaster", 1); f = 1 if e * side < 0 else -1; flat([(np.array(p)[::-f], X.at([0, 0, 1], [0, 1, 1])[::-f], tone("plaster", .72))], matof("plaster"), False)
        # скатики
        zr = z0 + H + rise + .06; yb = back(H + rise); yf = y0 + side * .28; n = 1 if lod() else 3; m = 1 if lod() else 4
        for i in range(n):
            for k in range(m):
                a0, a1 = i / n, (i + 1.15) / n; b0, b1 = yf + (yb - yf) * k / m, yf + (yb - yf) * (k + 1) / m; pt = lambda a, y, o: (x + e * (q + .2) * a, min(y, back(H + rise * (1 - a) - .1) if side < 0 else 9e9) if side < 0 else max(y, back(H + rise * (1 - a) - .1)), zr - (rise + .16) * a + o)
                Q = [pt(a0, b0, .0), pt(a1, b0, .05), pt(a1, b1, .05), pt(a0, b1, .0)]; f = 1 if e * side < 0 else -1; c = tone("roof", U(.8, 1.08)); X = Tex("roof", .4); flat([(np.array(Q)[::f], X.at([0, .4, .4, 0], [0, 0, .35, .35])[::f], c)] + ([(np.array([Q[1], Q[2], V(*Q[2]) - V(0, 0, .05), V(*Q[1]) - V(0, 0, .05)])[::f], np.zeros((4, 2)) + X.at(0, 0), np.array(INK) * 1.4)] if not lod() else []), matof("roof"), False)
        if not lod(): log((x, yf, zr - .05), (x + e * (q + .2), yf, zr - rise - .20), .07, .12, "brown", 1.25, up=(0, 0, 1))
    return lambda X_, S_: abs(X_ - x) < q - .02 and s - (H + .0) / max(dz, .3) < S_ < s + .02
def cottage():
    """Домик под соломой со сказочной картинки: белёные стены, гнутые раскосы, круглая дверь, крылечко, навес сбоку. Можно зайти."""
    w, d, z0, H, h = 7.2, 6.0, .42, 2.45, 3.3; S_ = sides(w, d); zt = z0 + H; node("shell")
    fr = [(-1.95, .86, z0 + .85, z0 + 1.95), (1.95, .86, z0 + .85, z0 + 1.95)]; DX = (0., 1.02, z0, z0 + 2.12); hb = lambda q: [(u - k / 2, u + k / 2, a, b) for u, k, a, b in q]
    for n, wins, dr in (("front", fr, True), ("back", [(-1.6, .8, z0 + .9, z0 + 1.9)], False), ("right", [(-1.2, .86, z0 + .85, z0 + 1.95), (1.35, .86, z0 + .85, z0 + 1.95)], False), ("left", [(1.2, .86, z0 + .85, z0 + 1.95)], False)):
        M = S_[n]; L = w if n in ("front", "back") else d; q = hb(wins) + ([(DX[0] - .51, DX[0] + .51, z0, DX[3])] if dr else [])
        stones(M, -L / 2 - .02, L / 2 + .02, -.3, z0 + .02, w=.05); frame_wall(M, -L / 2, L / 2, z0, zt, q, posts=() if dr else (0.,), braces=[((-L / 2 + .15, z0 + .75), (-L / 2 + .75, zt - .15), -.12), ((L / 2 - .15, z0 + .75), (L / 2 - .75, zt - .15), .12)]); shell_wall(M, -L / 2 + .2, L / 2 - .2, z0, zt, q)
        for i, (u, k, a, b) in enumerate(wins): window(M, u, k, a, b, .95, flowers=n != "back", inside=.22)
        if not dr: bar(M, (-L / 2, z0 + .72), (L / 2, z0 + .72), .10, .02) if not wins else None
    for x in (-1, 1):
        for y in (-1, 1): corner(x * (w / 2 - .06), y * (d / 2 - .06), 0, zt, .26)
    door(S_["front"], 0, .98, z0, 2.1, .95, hinge=True)
    # конёк идёт от фасада назад: фронтон над дверью. Строим вдоль x и поворачиваем не будем: солома по бокам
    half = w / 2
    for n in ("front", "back"): fronton(S_[n], half, zt, h * .985, [(0, .74, zt + .75, zt + 1.75)] if n == "front" else (), t=.80); n == "front" and window(S_[n], 0, .74, zt + .75, zt + 1.75, .95)
    turned(lambda: (thatch(-1, -d / 2 - .75, d / 2 + .55, zt + h, h, half, .75, tiers=6), thatch(1, -d / 2 - .75, d / 2 + .55, zt + h, h, half, .75, tiers=6), ridge_thatch(-d / 2 - .8, d / 2 + .6, zt + h)))
    for y in (-d / 2 - .62, d / 2 + .42):
        for s in (-1, 1): log((s * .02, y, zt + h - .10), (s * (half + .62), y, zt - .66), .12, .20, "brown", 1.2, up=(0, 0, 1))
    log((0, -d / 2 - .95, zt + h - .08), (0, d / 2 + .7, zt + h - .08), .2, .24, "brown", 1.2)
    # козырёк над дверью
    q = 1.0; zz = z0 + 2.9
    turned(lambda: [thatch(s, -d / 2 - 1.25 , -d / 2 + .0, zz + .1, .72, q, .12, tiers=2, T=.18, sag=0) for s in (-1, 1)] + [ridge_thatch(-d / 2 - 1.27, -d / 2, zz - .02, .26, .18, 0, 0)])
    for s in (-1, 1): log((s * .02, -d / 2 - 1.15, zz + .02), (s * 1.05, -d / 2 - 1.15, zz - .72), .09, .14, "brown", 1.25); log((s * .86, -d / 2 - .02, z0 + 1.35), (s * .86, -d / 2 - 1.05, z0 + 2.22), .11, .11, "brown", 1.2); log((s * .86, -d / 2, zz - .60), (s * .86, -d / 2 - 1.2, zz - .60), .12, .12, "brown", 1.2)
    steps(0, -d / 2 - .06, 2, 1.5, z0)
    # навес сбоку слева
    x = -w / 2
    turned(lambda: thatch(1, -d / 2 + .3, d / 2 - .8, zt - .12, .62, 1.9, .3, y0=w / 2 - .15, tiers=3, T=.22, sag=.05), -1)
    for y in (-d / 2 + .5, d / 2 - 1.1): log((x - 1.75, y, 0), (x - 1.75, y, 2.12), .16, .16, "brown", 1.2, up=(0, 1, 0)); log((x - 1.75, y, 1.55), (x - 1.2, y, 2.25), .09, .1, "brown", 1.2); solid((x - 1.75, y, 1.1), (.2, .2, 2.2))
    log((x - 1.75, -d / 2 + .3, 2.14), (x - 1.75, d / 2 - .9, 2.14), .13, .14, "brown", 1.2)
    if not lod(): barrel(x - .5, -d / 2 + .8); barrel(x - .52, -d / 2 + 1.5, 0, .9); [tube([(x - 1.5, 1.0 + .0, .12 + .2 * k), (x - .4, 1.0 + .0, .12 + .2 * k)], .10, "brown", 8, U(.9, 1.2)) for k in range(3)]; [tube([(x - 1.5, 1.22, .12 + .2 * k), (x - .4, 1.22, .12 + .2 * k)], .10, "brown", 8, U(.9, 1.2)) for k in range(4)]
    solid((x - .5, -d / 2 + 1.15, .45), (.6, 1.3, .9)); solid((x - .95, 1.1, .4), (1.2, .45, .8))
    chimney(1.9, 1.2, zt + .6, zt + h + .75, .74); bracket_lantern(S_["front"], .98, z0 + 1.62, .85)
    # клумба
    if not lod():
        for a, b in ((-3.4, -.95), (.95, 3.4)):
            for i in range(26): p = V(U(a, b), -d / 2 - U(.18, .62), 0); leaves(p, .16, 5, .30); [bloom(p + V(U(-.12, .12), U(-.12, .12), U(.24, .42)), U(.045, .07)) for _ in range(3)]
        inside_cottage(w, d, z0, zt)
    houses_solid(w, d, z0, zt, [(DX[0], 1.0, 2.12)])
def houses_solid(w, d, z0, zt, doors=(), th=.24, floor_=True):
    """Стены коробками с проёмом двери на фасаде."""
    if floor_: solid((0, 0, z0 / 2 - .1), (w, d, z0 + .2))
    solid((0, d / 2 - th / 2, zt / 2), (w, th, zt)); [solid((s * (w / 2 - th / 2), 0, zt / 2), (th, d, zt)) for s in (-1, 1)]; e = -w / 2; y = -d / 2 + th / 2
    for u, k, h in doors: a = u - k / 2; solid(((e + a) / 2, y, zt / 2), (a - e, th, zt)); solid((u, y, (z0 + h + zt) / 2), (k, th, zt - z0 - h)); e = u + k / 2
    solid(((e + w / 2) / 2, y, zt / 2), (w / 2 - e, th, zt)); solid((0, 0, zt + .1), (w, d, .2))
def turned(f, side=1):
    """То же, но повёрнуто: ось x рецепта становится осью y (конёк от фасада назад)."""
    n = len(mesh.CUR.buf); f(); A = np.array([[0, side * -1., 0], [1., 0, 0], [0, 0, 1.]]) if side == 1 else np.array([[0, -1., 0], [1., 0, 0], [0, 0, 1.]])
    for i in range(n, len(mesh.CUR.buf)): m, P, N, T_, C, F = mesh.CUR.buf[i]; mesh.CUR.buf[i] = (m, P @ A.T, N @ A.T, T_, C, F)
def inside_cottage(w, d, z, zt):
    a, b = w / 2 - .24, d / 2 - .24; floor(-a, a, -b, b, z + .005); ceiling(-a, a, -b, b, zt - .02, 4)
    hearth(1.75, b, z, 0, 1.7, .72, zt - z); LAMPS.append(((1.75, b - .75, z + .7), (1, .45, .13), 60000, 7., True)); LAMPS.append(((-.4, -.4, zt - .75), (1, .66, .34), 17000, 6., False)); lantern((-.4, -.4, zt - .95), .8, .28)
    solid((1.75, b - .36, z + 1.2), (1.75, .74, 2.4))
    # кровать под лоскутным одеялом
    x, y = -a + 1.05, b - .55
    with outline(.010): cbox((2.05, 1.02, .30), (x, y, z + .28), "brown", 1.2); [cbox((.09, 1.04, h), (x + s * 1.0, y, z + h / 2), "brown", 1.25) for s, h in ((-1, 1.05), (1, .72))]
    cbox((1.9, .92, .16), (x, y, z + .48), "canvas", .95, c=.04, hull=False)
    for i in range(6):
        for k in range(4): cbox((.225, .24, .06), (x - .42 + .235 * i, y - .37 + .245 * k, z + .575), ("leather", "canvas", "copper", "thatch")[(i * 3 + k) % 4], U(.75, 1.05), c=.012, hull=False)
    ball((x - .72, y, z + .62), .27, "canvas", 1.05, 2, (.62, 1.35, .42), power=2.6); solid((x, y, z + .3), (2.1, 1.05, .6)); SEATS.append(("bed", "Лечь на кровать", "Lie", (x + .2, y - .75, z), (x - .62, y, z + .82), 90, 40, (x + .2, y - .85, z), 1.3))
    table(-.9, -1.45, z, 1.5, .75); [mug((-.9 + q, -1.45 + r, z + .76)) for q, r in ((-.45, .1), (.4, -.12))]; ball((-.85, -1.42, z + .84), .13, "oak", 1.1, 2, (1.4, 1, .75)); solid((-.9, -1.45, z + .38), (1.5, .75, .76))
    for s in (-1, 1): solid((-.9, -1.45 + s * .7, z + .22), (1.5, .28, .44))
    SEATS.append(("bench", "Сесть за стол", "Sit", (-.9, -.75, z), (-.9, -.80, z + 1.22), 180, -12, (-.9, -.35, z), 1.2))
    # полка с банками и пучки трав
    M = inner(sides(w, d)["left"], .24)
    for v in (1.25, 1.7):
        cbox((.24, 1.7, .05), (-a + .13, -.35, z + v), "brown", 1.2)
        for i in range(8): lathe([(.05, 0), (.06, .10), (.035, .15)], frame((-a + .13, -1.05 + .2 * i, z + v + .025), (1, 0, 0), (0, 1, 0)), 7, ("copper", "canvas", "brass", "leather")[mesh.R.randrange(4)], U(.8, 1.1))
    for i in range(7): p = V(-1.6 + .5 * i, U(-.3, .5), zt - .32); leaves(p - V(0, 0, .22), .07, 9, -.24, ("#6d7f3a", "#8a7a3c", "#5d7a3a", "#a08aa8"))
    chair(1.45, 1.05, z, 150); SEATS.append(("armchair", "Сесть у огня", "Sit", (1.3, .75, z), (1.45, 1.0, z + 1.18), 175, -8, (.7, .7, z), 1.2)); solid((1.45, 1.05, z + .25), (.5, .5, .5))
def chair(x, y, z, yaw=0):
    A = rotz(yaw); P = lambda a, b, c: A @ V(a, b, c) + V(x, y, z)
    with outline(.009):
        cbox((.46, .46, .05), P(0, 0, .45), "oak", .95, rot=A)
        for a in (-1, 1): [cbox((.05, .05, .45 if b < 0 else 1.0), P(a * .19, b * .19, .225 if b < 0 else .5), "brown", 1.2, rot=A) for b in (-1, 1)]
        for v in (.68, .90): cbox((.38, .035, .12), P(0, .19, v), "oak", 1., rot=A)
LAMPS = []; SEATS = []
def tavern():
    """Таверна: каменный низ, фахверк, второй этаж навесом, балкон, слуховые окна, вывеска. Зал открыт."""
    w, d, z0, H = 10.6, 7.6, .55, 2.85; zt = z0 + H; o = .45; H2 = 2.5; zu = zt + .24; zr = zu + H2; h = 3.5; S_ = sides(w, d); T_ = sides(w + .3, d + 2 * o); node("shell"); DX = -1.6
    fr = [(-4.0, 1.25, z0 + .95, z0 + 2.15), (1.1, 1.25, z0 + .95, z0 + 2.15), (3.5, 1.25, z0 + .95, z0 + 2.15)]; hb = lambda q: [(u - k / 2, u + k / 2, a, b) for u, k, a, b in q]
    for n, wins in (("front", fr), ("back", [(-3, .9, z0 + 1.1, z0 + 2.1), (0, .9, z0 + 1.1, z0 + 2.1)]), ("right", [(-1.7, 1., z0 + 1., z0 + 2.1), (1.7, 1., z0 + 1., z0 + 2.1)]), ("left", [(1.9, 1., z0 + 1., z0 + 2.1)])):
        M = S_[n]; L = w if n in ("front", "back") else d; q = hb(wins) + ([(DX - .6, DX + .6, z0, z0 + 2.3)] if n == "front" else [])
        stones(M, -L / 2 - .03, L / 2 + .03, -.4, z0 + .72, [(a, b, c, e) for a, b, c, e in q if c < z0 + .1], w=.07); frame_wall(M, -L / 2, L / 2, z0 + .7, zt, q, posts=(-2.75, -.5, 2.3) if n == "front" else (-1.0, 1.3) if n == "back" else (0,), braces=[((-L / 2 + .15, z0 + .85), (-L / 2 + .8 if n != "front" else -L / 2 + .55, zt - .15), -.1), ((L / 2 - .15, z0 + .85), (L / 2 - .8, zt - .15), .1)]); shell_wall(M, -L / 2 + .2, L / 2 - .2, z0, zt, q)
        for u, k, a, b in wins: window(M, u, k, a, b, 0, (2, 1), flowers=n == "front", lead=n in ("front", "right"), inside=.24)
    door(S_["front"], DX, 1.16, z0, 2.25, .9, hinge=True); steps(DX, -d / 2 - .08, 3, 1.9, z0); bracket_lantern(S_["front"], DX - .98, z0 + 1.85, .95); bracket_lantern(S_["front"], DX + 1.0, z0 + 1.85, .95)
    # выпуски балок и второй этаж
    for i in range(13): x = -w / 2 + .1 + (w - .2) * i / 12; [log((x, s * (d / 2 - .1), zt + .10), (x, s * (d / 2 + o + .06), zt + .10), .17, .20, "brown", 1.2) for s in (-1, 1)] if not lod() else None
    solid((0, 0, zt + .15), (w + .3, d + 2 * o, .3)); q = np.array([(-w / 2 - .15, -d / 2 - o, zt + .2), (w / 2 + .15, -d / 2 - o, zt + .2), (w / 2 + .15, d / 2 + o, zt + .2), (-w / 2 - .15, d / 2 + o, zt + .2)])[::-1]; flat([(q, Tex("brown", 1.).at([0, 3, 3, 0], [0, 0, .5, .5]), tone("brown", .6))], matof("brown"), False)
    up = [(-3.9, .95, zu + .85, zu + 1.95), (-1.6, .95, zu + .85, zu + 1.95), (3.9, .95, zu + .85, zu + 1.95)]; BX = 1.35
    for n, wins in (("front", up), ("back", [(-3.2, .95, zu + .85, zu + 1.95), (0, .95, zu + .85, zu + 1.95), (3.2, .95, zu + .85, zu + 1.95)]), ("right", [(-1.9, .95, zu + .85, zu + 1.95), (1.9, .95, zu + .85, zu + 1.95)]), ("left", [(-1.9, .95, zu + .85, zu + 1.95), (1.9, .95, zu + .85, zu + 1.95)])):
        M = T_[n]; L = w + .3 if n in ("front", "back") else d + 2 * o; q = hb(wins) + ([(BX - .45, BX + .45, zu, zu + 2.05)] if n == "front" else []); us = sorted(u for u, *_ in wins) ; br = []
        for u, k, a, b in wins: br += [((u - k / 2 - .2, zu + .12), (u - k / 2 - .62, zu + .95), .08), ((u + k / 2 + .2, zu + .12), (u + k / 2 + .62, zu + .95), -.08)] if L > 9 or True else []
        frame_wall(M, -L / 2, L / 2, zu, zr, q, posts=[u + s * (k / 2 + .10) for u, k, *_ in wins for s in (-1, 1)], braces=br); [window(M, *u, 0, (1, 2), lead=True) for u in wins]
    door(T_["front"], BX, .88, zu, 2.0, 0)
    # балкон
    y = -d / 2 - o; bw = 2.7; by = 1.15
    for i in range(6): x = BX - bw / 2 + bw * (i + .5) / 6; cbox((bw / 6 - .015, by, .06), (x, y - by / 2, zu + .02), "oak", U(.8, 1.)) if not lod() else None
    if lod(): cbox((bw, by, .1), (BX, y - by / 2, zu), "oak", .9)
    for s in (-1, 1): log((BX + s * (bw / 2 - .1), y + .1, zu - .09), (BX + s * (bw / 2 - .1), y - by, zu - .09), .14, .16); log((BX + s * (bw / 2 - .1), y + .4, zt - 1.0), (BX + s * (bw / 2 - .1), y - by * .8, zu - .16), .12, .13, "brown", 1.2)
    rail = lambda a, b: (log((*a, zu + 1.0), (*b, zu + 1.0), .10, .09, "brown", 1.25), [cbox((.05, .05, .95), (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, zu + .5), "brown", 1.2, hull=False, c=.008) for t in np.linspace(.06, .94, max(2, round(math.dist(a, b) / .24)))] if not lod() else 0)
    P = [(BX - bw / 2 + .06, y), (BX - bw / 2 + .06, y - by + .06), (BX + bw / 2 - .06, y - by + .06), (BX + bw / 2 - .06, y)]; [rail(a, b) for a, b in zip(P, P[1:])]; [log((*p, zu), (*p, zu + 1.12), .11, .11, "brown", 1.25, up=(0, 1, 0)) for p in P[1:3]]
    lod() or flowerbox((BX, y - by - .05, zu + .86), 1.8, np.eye(3))
    # крыша вдоль x: два слуховых окна
    run = d / 2 + o; zz = zr + h; x0, x1 = -w / 2 - .75, w / 2 + .75; hold = []
    class F_: pass
    sl = math.atan2(h, run); Pf = lambda x, s, o_=0.: V(x, -(s * math.cos(sl) + o_ * math.sin(sl)), zz - s * math.sin(sl) + o_ * math.cos(sl)); L = math.hypot(h, run) + .55 / math.cos(sl)
    cuts = [dormer(Pf, L, x, L * .72) for x in (-3.0, 3.0)]; cut = lambda x, s: any(c(x, s) for c in cuts)
    shingles(-1, x0, x1, zz, h, run, .55, sag=.10, moss=6, cut=cut); shingles(1, x0, x1, zz, h, run, .55, sag=.10, moss=7)
    ridge(x0, x1, zz, .10)
    for n in ("right", "left"): fronton(T_[n], run, zr, h - .06, [(0, .9, zr + .9, zr + 2.0)]); window(T_[n], 0, .9, zr + .9, zr + 2.0, 0, (1, 2), lead=True)
    gable_boards(x0, x1, zz, h, run, .55)
    chimney(-3.6, 1.7, zr + 1.0, zz + 1.0, .95); chimney(4.2, -.9, zr + 1.6, zz + .55, .66)
    # вывеска
    x = -w / 2 + .5; yy = -d / 2 - o; log((x, yy + .1, zu + .75), (x, yy - 1.35, zu + .75), .11, .13, "brown", 1.25); log((x, yy + .05, zu + .05), (x, yy - .7, zu + .72), .08, .09, "brown", 1.2)
    if not lod():
        for q in (.5, 1.15): tube([(x, yy - q, zu + .7), (x, yy - q, zu + .45)], .012, "iron", 5)
        with outline(.012): cbox((.07, .95, .72), (x, yy - .82, zu + .08), "oak", .95, c=.02)
        for s in (-1, 1):
            cbox((.02, .87, .05), (x + s * .04, yy - .82, zu + .40), "brown", 1.4, hull=False); cbox((.02, .87, .05), (x + s * .04, yy - .82, zu - .24), "brown", 1.4, hull=False); c = V(x + s * .045, yy - .82, zu + .06)
            for (a, b, p, q, t, r) in ((.30, .34, 0, -.02, 1.1, "brass"), (.32, .10, 0, .17, 1.2, "canvas"), (.05, .22, .21 * 1, -.02, 1.0, "brass")): cbox((.03, a, b), c + V(0, p, q), r, t, c=.01, hull=False)
    # лавки, бочки у входа
    if not lod(): barrel(-4.9, -d / 2 - .55); barrel(-4.3, -d / 2 - .62, 0, .92); crate(-4.65, -d / 2 - 1.15, 0, .5, 14); bench(2.3, -d / 2 - .55, 0, 2.2); inside_tavern(w, d, z0, zt)
    solid((-4.6, -d / 2 - .6, .45), (1.2, .65, .9)); solid((2.3, -d / 2 - .55, .24), (2.2, .4, .48))
    houses_solid(w, d, z0, zt, [(DX, 1.2, 2.3)]); ivy(S_["right"], 3.3, zt + .2, 1.0)
def ridge(x0, x1, z, sag=.1, y0=0, w=.24):
    if lod(): cbox((x1 - x0, w, .12), ((x0 + x1) / 2, y0, z + .06), "roof", .9); return
    n = round((x1 - x0) / .45); cx, cw = (x0 + x1) / 2, (x1 - x0) / 2
    for i in range(n):
        a, b = x0 + (x1 - x0) * i / n, x0 + (x1 - x0) * (i + 1.12) / n; z_ = z - sag * (1 - (((a + b) / 2 - cx) / cw)**2) + .10 + .01 * (i % 2); c = np.ones(3) * U(.8, 1.1); X = Tex("roof", .3)
        for s in (-1, 1): q = [(a, y0, z_ + .02), (b, y0, z_ + .02), (b, y0 + s * w, z_ - w * .62), (a, y0 + s * w, z_ - w * .62)][::-s]; e = [(a, y0 + s * w, z_ - w * .62), (b, y0 + s * w, z_ - w * .62), (b, y0 + s * w, z_ - w * .62 - .05), (a, y0 + s * w, z_ - w * .62 - .05)][::-s]; flat([(np.array(q), X.at([0, 0, .2, .2], [0, b - a, b - a, 0])[::-s], c), (np.array(e), X.at([0, 0, 0, 0], [0, .1, .1, 0]), np.array(INK) * 1.4)], "paint", False)
def gable_boards(x0, x1, z, h, run, ov, y0=0, t=1.2, tips=True):
    sl = h / run
    for x in (x0 + .06, x1 - .06):
        for s in (-1, 1): log((x, y0 + s * .02, z - .04), (x, y0 + s * (run + ov), z - .04 - sl * (run + ov)), .09, .24, "brown", t, up=(0, 0, 1))
    for s in (-1, 1):
        if not lod(): log((x0 + .05, y0 + s * (run + ov - .10), z - sl * (run + ov) + .0), (x1 - .05, y0 + s * (run + ov - .10), z - sl * (run + ov) + .0), .06, .15, "brown", 1.1)
def bench(x, y, z=0, l=1.8, yaw=0):
    A = rotz(yaw); P = lambda a, b, c: A @ V(a, b, c) + V(x, y, z)
    with outline(.010): cbox((l, .36, .07), P(0, 0, .45), "oak", U(.85, 1.), rot=A, c=.015); [cbox((.10, .32, .42), P(s * l * .36, 0, .21), "brown", 1.15, rot=A) for s in (-1, 1)]
def ivy(M, u, v, w):
    """Плющ по стене вниз."""
    if lod(): return
    G = []
    for _ in range(170):
        t = U(0, 1)**1.4; x = u + U(-1, 1) * w * (1 - .7 * t); y = v - 3.0 * t; a = U(-1, 1); s = U(.05, .10); p = ap(M, [(x - s, y, .07), (x, y - s * 1.3, .10), (x + s, y, .07), (x, y + s * .8, .05)]); G.append((p, lin(MOSS[mesh.R.randrange(4)]) * U(.6, 1.1)))
    colour(G, "leaf")
def inside_tavern(w, d, z, zt):
    a, b = w / 2 - .24, d / 2 - .24; floor(-a, a, -b, b, z + .005); ceiling(-a, a, -b, b, zt - .02, 6)
    hearth(a, .6, z, -90, 2.1, .85, zt - z); LAMPS.append(((a - .9, .6, z + .7), (1, .45, .13), 90000, 9., True)); solid((a - .42, .6, z + 1.2), (.88, 2.15, 2.4))
    for x, y in ((-2.2, -.2), (1.8, -.4)): lantern((x, y, zt - 1.0), 1., .35); LAMPS.append(((x, y, zt - .75), (1, .66, .34), 24000, 7., False))
    # стойка и полки
    X, Y = -a + 2.0, b - 1.55
    with outline(.011):
        cbox((3.6, .62, .08), (X - .1, Y, z + 1.08), "oak", 1.05, c=.02); cbox((3.4, .42, 1.03), (X - .1, Y + .04, z + .52), "brown", 1.1)
        for i in range(8): cbox((.05, .03, .92), (X - 1.7 + .46 * i, Y - .185, z + .52), "brown", 1.45, hull=False)
    solid((X - .1, Y, z + .55), (3.6, .6, 1.1))
    for i, x in enumerate((-.9, .1, .9)): mug((X + x, Y - .1 + .1 * (i % 2), z + 1.12))
    for v in (1.0, 1.5, 2.0):
        cbox((3.4, .28, .05), (X - .1, b - .15, z + v), "brown", 1.2)
        for i in range(13):
            p = (X - 1.65 + .26 * i + U(-.03, .03), b - .15, z + v + .025); k = mesh.R.randrange(3); fr = frame(p, (1, 0, 0), (0, 1, 0)); r = ("copper", "brass", "leather", "canvas", "iron")[mesh.R.randrange(5)]
            lathe([(.045, 0), (.05, .16), (.018, .22), (.018, .30)] if k else [(.07, 0), (.085, .10), (.06, .17)], fr, 7, r, U(.7, 1.1))
    for i in range(3): barrel(-a + .4 + .0, -.6 + .72 * i - .3, z, .95)
    solid((-a + .4, .1, z + .4), (.65, 2.2, .85))
    for k, (x, y, q) in enumerate(((1.4, -1.9, 0), (2.6, 2.2, 0), (-3.4, -2.3, 0))):
        table(x, y, z, 1.9, .85, q); solid((x, y, z + .38), (1.9, .85, .76)); [solid((x, y + s * .745, z + .22), (1.9, .28, .44)) for s in (-1, 1)]; [mug((x + U(-.8, .8), y + U(-.25, .25), z + .76)) for _ in range(3)]; lantern((x, y, z + .76), .55); s = -1 if k == 1 else 1
        SEATS.append((f"table{k + 1}", "Сесть за стол", "Sit", (x, y + s * .75, z), (x, y + s * .78, z + 1.24), 180 if s > 0 else 0, -10, (x, y + s * 1.15, z), 1.2))
    LAMPS.append(((1.4, -1.9, z + 1.2), (1, .62, .3), 9000, 4., False))
def smithy():
    """Кузница: каменный помост и стены, горн светится, наковальня, инструменты; рядом жилая часть с побелкой."""
    w, d, z0, H, h = 8.2, 6.2, .5, 2.7, 2.7; zt = z0 + H; node("smithy"); open_ = 4.3; xm = -w / 2 + open_
    stone_box(-w / 2 - .6, w / 2 + .15, -d / 2 - .7, d / 2 + .15, -.5, z0, 1., cap=1.12); solid((-.22, -.27, z0 / 2 - .1), (w + .75, d + .85, z0 + .2)); steps(-1.0, -d / 2 - .72, 2, 1.8, z0)
    # жилая часть справа
    M = frame(((xm + w / 2) / 2, -d / 2, 0), (1, 0, 0), (0, 0, 1)); L = w / 2 - xm; q = [(-.2, .9, z0 + 1.0, z0 + 2.05)]
    for n, M, L, wins in (("f", M, L, [(0.75, .9, z0 + 1.0, z0 + 2.05)]), ("b", frame((0, d / 2, 0), (-1, 0, 0), (0, 0, 1)), w, [(-2.4, .9, z0 + 1.0, z0 + 2.05)]), ("r", frame((w / 2, 0, 0), (0, 1, 0), (0, 0, 1)), d, [(-1.4, .9, z0 + 1.0, z0 + 2.05), (1.4, .9, z0 + 1.0, z0 + 2.05)]), ("m", frame((xm, 0, 0), (0, -1, 0), (0, 0, 1)), d, [])):
        H_ = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; frame_wall(M, -L / 2, L / 2, z0, zt, H_, posts=(0,) if n in "rb" else (), braces=[((L / 2 - .15, z0 + .3), (L / 2 - .75, zt - .15), .1), ((-L / 2 + .15, z0 + .3), (-L / 2 + .75, zt - .15), -.1)] if n != "f" else []); [window(M, *u, 0, (1, 2), lead=n == "r", shutters=n == "f") for u in wins]
    door(frame(((xm + w / 2) / 2, -d / 2, 0), (1, 0, 0), (0, 0, 1)), -.85, .95, z0, 2.05, .9); bracket_lantern(frame(((xm + w / 2) / 2, -d / 2, 0), (1, 0, 0), (0, 0, 1)), -.05, z0 + 1.7, .85)
    solid(((xm + w / 2) / 2, 0, zt / 2), (L if False else w / 2 - xm, d, zt)); solid((-w / 2 + open_ / 2, d / 2 - .15, zt / 2), (open_, .3, zt))
    for x, y in ((-w / 2 + .15, -d / 2 + .15), (-w / 2 + .15, .2)): log((x, y, z0), (x, y, zt), .24, .24, "brown", 1.2, up=(0, 1, 0), c=.02); log((x, y, zt - .75), (x + .7, y, zt - .05), .1, .12); solid((x, y, zt / 2), (.26, .26, zt))
    log((-w / 2 - .05, -d / 2 + .15, zt - .1), (xm, -d / 2 + .15, zt - .1), .2, .24); log((-w / 2 + .15, -d / 2, zt - .1), (-w / 2 + .15, d / 2, zt - .1), .2, .24)
    # горн
    x, y = -w / 2 + 1.5, d / 2 - 1.05; stone_box(x - .95, x + .95, y - .7, y + .7, z0, z0 + .85, 1.05, cap=.7); solid((x, y, z0 + .8), (1.9, 1.4, 1.6))
    if lod(): stone_box(x - .7, x + .7, y - .2, y + .7, z0 + .85, zt + .4, .9)
    else:
        for s in (-1, 1): stone_box(x + s * .78 - .17, x + s * .78 + .17, y - .35, y + .7, z0 + .85, z0 + 1.55, 1.)
        lathe([(1.05, 0), (.42, 1.15), (.42, 1.3)], frame((x, y + .15, z0 + 1.55), (1, 0, 0), (0, 1, 0)), 4, "mason", .95, 0, a0=math.pi / 4, cap=False); colour([([(x - .6, y + .69, z0 + .86), (x + .6, y + .69, z0 + .86), (x + .6, y + .69, z0 + 1.6), (x - .6, y + .69, z0 + 1.6)], np.array([.5, .12, .02]))], "glow")
        for i in range(26): ball((x + U(-.5, .5), y + U(-.45, .5), z0 + .88 + U(0, .06)), U(.06, .10), "iron", .28, 0 or 1, jit=.2, hull=False, flatten=True)
        for i in range(14): p = V(x + U(-.35, .35), y + U(-.2, .45), z0 + .95); colour([([p + V(-.06, 0, 0), p + V(.06, 0, 0), p + V(0, 0, .10)], np.array([1, .35, .05]) * U(.7, 1))], "glow")
        flames((x, y + .15, z0 + .92), .55, 8)
        # наковальня на колоде
        ax, ay = -1.55, -.7
        with outline(.012): lathe([(.27, 0), (.25, .5)], frame((ax, ay, z0), (1, 0, 0), (0, 1, 0)), 10, "brown", 1.2); cbox((.42, .22, .10), (ax, ay, z0 + .56), "iron", .8, c=.02); cbox((.20, .13, .13), (ax, ay, z0 + .67), "iron", .8); cbox((.55, .20, .14), (ax, ay, z0 + .79), "iron", 1.05, c=.02)
        lathe([(.075, 0), (.06, .12), (.01, .30)], frame((ax - .27, ay, z0 + .80), (0, 1, 0), (0, 0, 1)), 8, "iron", 1.); log((ax + .05, ay + .02, z0 + .885), (ax + .42, ay + .16, z0 + .885), .035, .035, "oak", 1.); cbox((.09, .16, .08), (ax + .05, ay + .02, z0 + .90), "iron", .9)
        # инструменты на стене
        W = frame((xm - .03, 0, 0), (0, -1, 0), (0, 0, 1)); bar(W, (-1.9, z0 + 2.05), (.6, z0 + 2.05), .10, .05)
        for i in range(9): u = -1.75 + .27 * i; l = U(.45, .75); p = ap(W, [[u, z0 + 2.0, .08], [u, z0 + 2.0 - l, .08]]); log(p[0], p[1], .03, .03, "oak", 1.); cbox((.05, U(.10, .2), .09), p[1], "iron", U(.8, 1.1))
        barrel(-.55, 1.9, z0, 1.); barrel(-3.55, -2.45, z0, .95); crate(-.6, 1.05, z0, .55, 8)
        for k in range(4): tube([(-3.6, .6 + .0 * k, z0 + .1 + .13 * k), (-3.6 + 0, 1.9, z0 + .1 + .13 * k)], .07, "brown", 7, U(.9, 1.2))
    solid((-1.55, -.7, z0 + .4), (.6, .4, .85)); solid((-.55, 1.5, z0 + .4), (.65, 1.5, .85))
    LAMPS.append(((x, y - .6, z0 + 1.3), (1, .42, .12), 90000, 9., False))
    run = d / 2 + .15; zz = zt + h; x0, x1 = -w / 2 - .65, w / 2 + .6; shingles(-1, x0, x1, zz, h, run, .75, sag=.12, moss=5); shingles(1, x0, x1, zz, h, run, .6, sag=.12, moss=5); ridge(x0, x1, zz, .12); gable_boards(x0, x1, zz, h, run, .62)
    fronton(frame((w / 2, 0, 0), (0, 1, 0), (0, 0, 1)), run, zt, h - .06, [(0, .8, zt + .6, zt + 1.5)]); window(frame((w / 2, 0, 0), (0, 1, 0), (0, 0, 1)), 0, .8, zt + .6, zt + 1.5, 0, (1, 1), lead=True); fronton(frame((-w / 2, 0, 0), (0, -1, 0), (0, 0, 1)), run, zt, h - .06, kind="planks")
    chimney(x, y + .15, zt + .3, zz + .7, .95)
def izba(name="izba", seed=0, roof="shingle"):
    """Фахверковая изба с картинок 4 и 5: каменный цоколь, крыша из дранки, дверь на фасаде под фронтоном."""
    w, d, z0, H, h = 6.0, 6.6, .55, 2.35, 2.9; zt = z0 + H; node(name); S_ = sides(w, d)
    for n, wins in (("front", [(1.55, .8, z0 + .9, z0 + 1.8)]), ("back", []), ("right", [(-1.6, .85, z0 + .85, z0 + 1.8), (1.5, .85, z0 + .85, z0 + 1.8)]), ("left", [(-1.5, .85, z0 + .85, z0 + 1.8), (1.6, .85, z0 + .85, z0 + 1.8)])):
        M = S_[n]; L = w if n in ("front", "back") else d; q = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; stones(M, -L / 2 - .05, L / 2 + .05, -.5, z0 + .02, w=.10); frame_wall(M, -L / 2, L / 2, z0, zt, q, posts=(.75,) if n == "front" else (0,), braces=[((-L / 2 + .15, z0 + .25), (-L / 2 + .75, zt - .15), -.1)] * (n != "front") + [((L / 2 - .15, z0 + .25), (L / 2 - .75, zt - .15), .1)] * (n != "front")); [window(M, *u, 0, (1, 2), lead=n != "front", shutters=n != "front" and seed) for u in wins]
    for x in (-1, 1): [corner(x * (w / 2 - .05), y * (d / 2 - .05), z0 - .05, zt, .24) for y in (-1, 1)]
    door(S_["front"], -.7, 1.0, z0, 2.05, .0 if not seed else .9); steps(-.7, -d / 2 - .12, 3, 1.5, z0); bracket_lantern(S_["front"], .25, z0 + 1.65, .85)
    half = w / 2; fronton(S_["front"], half, zt, h - .06, [(0, .75, zt + .55, zt + 1.4)]); window(S_["front"], 0, .75, zt + .55, zt + 1.4, 0, (1, 1), lead=True); fronton(S_["back"], half, zt, h - .06)
    x0, x1 = -d / 2 - .7, d / 2 + .5
    if roof == "shingle": turned(lambda: (shingles(-1, x0, x1, zt + h, h, half, .6, sag=.10, moss=4), shingles(1, x0, x1, zt + h, h, half, .6, sag=.10, moss=4), ridge(x0, x1, zt + h, .10), gable_boards(x0, x1, zt + h, h, half, .6)))
    else:
        turned(lambda: (thatch(-1, x0, x1, zt + h, h, half, .65), thatch(1, x0, x1, zt + h, h, half, .65), ridge_thatch(x0 - .05, x1 + .05, zt + h)))
        for s in (-1, 1): log((s * .02, x0 + .12, zt + h - .10), (s * (half + .55), x0 + .12, zt - .62), .10, .18, "brown", 1.2)
    chimney(1.35, 1.5, zt + .8, zt + h + .7, .78); solid((0, 0, zt / 2), (w + .2, d + .2, zt)); lod() or [flowers_row(1.0, 2.9, -d / 2 - .4, 16), ivy(S_["left"], -2.6, zt, .8)]
def flowers_row(a, b, y, n):
    for i in range(n): p = V(U(a, b), y + U(-.2, .2), 0); leaves(p, .15, 5, .28); [bloom(p + V(U(-.1, .1), U(-.1, .1), U(.24, .4)), U(.045, .07)) for _ in range(3)]
def workshop():
    """Мастерская с картинки 2: круглая крыша с железными дугами, медный котёл, тепличка на фасаде, наблюдательная будка."""
    w, d, z0, H = 6.4, 7.0, .45, 2.0; zt = z0 + H; node("workshop"); S_ = sides(w, d); R0 = w / 2 + .28; arcz = lambda y: math.sqrt(max(R0 * R0 - y * y, 0)); rise = 1.0
    for n, wins in (("front", []), ("back", [(0, .9, z0 + .9, z0 + 1.8)]), ("right", [(-1.7, .85, z0 + .75, z0 + 1.6), (1.7, .85, z0 + .75, z0 + 1.6)]), ("left", [(-1.7, .85, z0 + .75, z0 + 1.6), (1.7, .85, z0 + .75, z0 + 1.6)])):
        M = S_[n]; L = w if n in ("front", "back") else d; q = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; stones(M, -L / 2, L / 2, -.4, z0 + .02, w=.05); top = (lambda u: zt + arcz(u) * rise - .06) if n in ("front", "back") else None
        frame_wall(M, -L / 2, L / 2, z0, zt, q, posts=(0,) if n in ("right", "left") else ()); [window(M, *u, 0, (1, 1)) for u in wins]
        if top:
            m = 4 if lod() else 24
            for i in range(m): a, b = -w / 2 + w * i / m, -w / 2 + w * (i + 1) / m; prism([(a, zt), (b, zt), (b, top(b)), (a, top(a))], .035, M, "oak", np.ones(3) * U(.78, 1.02) * tint(), .008, grain=1, hull=False, w0=-.02)
            bar(M, (-w / 2, zt), (w / 2, zt), .2, .06, 1.2)
    # круглая крыша дранкой
    x0, x1 = -d / 2 - .55, d / 2 + .4; rows = 6 if lod() else 22; A = np.linspace(-math.pi / 2 * .98, math.pi / 2 * .98, rows + 1)
    def roof():
        G = []; Pt = lambda x, a, o=0: V(x, (R0 + o) * math.sin(a), zt + (R0 + o) * math.cos(a) * rise)
        for i in range(rows // 2):
            for s in (-1, 1):
                a0, a1 = A[rows // 2 + i], A[rows // 2 + i + 1] + .035; x = x0 + U(-.2, 0)
                while x < x1 - .04:
                    a = max(x, x0); b = min(x + (9 if lod() else U(.26, .42)), x1); x = b if b < x1 else 99
                    if b - a < .05: continue
                    g = .007; c = tone("roof", U(.78, 1.1)); X = Tex("roof", b - a); q = [Pt(a + g, s * a0, .02), Pt(b - g, s * a0, .02), Pt(b - g, s * a1, .075), Pt(a + g, s * a1, .075)]; e = [q[3], q[2], Pt(b - g, s * a1, .03), Pt(a + g, s * a1, .03)]; f = -1 if s > 0 else 1; G.append((np.array(q)[::f], X.at([0, 0, .35, .35], [0, b - a, b - a, 0])[::f], c)); G.append((np.array(e)[::f], X.at([0, 0, 0, 0], [0, .1, .1, 0]), np.array(INK) * 1.4 if not lod() else c * .4))
        flat(G, matof("roof"), False)
        k = np.linspace(-math.pi / 2, math.pi / 2, 7 if lod() else 21)
        for x in (x0 + .06, x1 - .06):
            with outline(.014): sweep(np.array([Pt(x, a, .03) for a in k]), (1, 0, 0), .13, .17, "iron", 1.05)
        for x in (-1.2, 1.2):
            if not lod(): strap(np.array([Pt(x, a, .07) for a in k]), np.array([V(0, math.sin(a), math.cos(a)) for a in k]), .11, .02, riv=.4, rr=.02)
        for _ in range(5):
            if not lod(): c, r = (U(x0 + 1, x1 - 1), U(-1.2, 1.2)), U(.35, .8); mossy(lambda x, s, o=0.: Pt(x, s / R0, o + .02), c[0], c[1] * R0 * .8, r, None, 99, x0, x1)
    turned(roof)
    # дверь, тепличка, лестница, будка
    M = S_["front"]; door(M, 1.3, 1.05, z0, 2.05, .0); steps(1.3, -d / 2 - .1, 2, 1.6, z0); bracket_lantern(M, .45, z0 + 1.75, .95)
    gx, gz = -1.35, z0 + 1.15; gw, gd, gh = 2.0, .75, 1.35
    cbox((gw + .1, gd + .1, .16), (gx, -d / 2 - gd / 2, gz), "brown", 1.25) if lod() else log((gx - gw / 2 - .05, -d / 2 - gd / 2, gz), (gx + gw / 2 + .05, -d / 2 - gd / 2, gz), gd + .1, .16, "brown", 1.25)
    for s in (-1, 1): log((gx + s * gw * .36, -d / 2, gz - .75), (gx + s * gw * .36, -d / 2 - gd * .8, gz - .08), .10, .11, "brown", 1.2)
    y = -d / 2 - gd
    for (P, col) in (([(gx - gw / 2, y, gz + .08), (gx + gw / 2, y, gz + .08), (gx + gw / 2, y, gz + gh), (gx - gw / 2, y, gz + gh)], .55), ([(gx - gw / 2, y, gz + gh), (gx + gw / 2, y, gz + gh), (gx + gw / 2, -d / 2, gz + gh + .5), (gx - gw / 2, -d / 2, gz + gh + .5)], .45), *(([(gx + s * gw / 2, y, gz + .08), (gx + s * gw / 2, -d / 2, gz + .08), (gx + s * gw / 2, -d / 2, gz + gh + .5), (gx + s * gw / 2, y, gz + gh)], .5) for s in (-1, 1))): colour([(P, np.array([.42, .52, .26]) * col)], "glow")
    if not lod():
        for i in range(6): x = gx - gw / 2 + gw * i / 5; log((x, y - .02, gz + .05), (x, y - .02, gz + gh), .05, .05, "canvas", 1.0); log((x, y - .02, gz + gh), (x, -d / 2, gz + gh + .52), .05, .05, "canvas", 1.)
        for v in (.08, .72, gh): log((gx - gw / 2 - .03, y - .025, gz + v), (gx + gw / 2 + .03, y - .025, gz + v), .05, .06, "canvas", 1.)
        for i in range(12): p = V(gx - gw / 2 + .12 + .16 * i, y - .06, gz + .12); leaves(p, .09, 8, U(.3, .6)); bloom(p + V(0, -.05, U(.3, .6)), .05)
    bx, by, bz = .9, .9, zt + R0 * rise - .25; bw = 1.5
    for M2, L in ((frame((bx, by - bw / 2, 0), (1, 0, 0), (0, 0, 1)), bw), (frame((bx, by + bw / 2, 0), (-1, 0, 0), (0, 0, 1)), bw), (frame((bx + bw / 2, by, 0), (0, 1, 0), (0, 0, 1)), bw), (frame((bx - bw / 2, by, 0), (0, -1, 0), (0, 0, 1)), bw)): 
        for i in range(1 if lod() else 7): m = 1 if lod() else 7; a, b = -L / 2 + L * i / m, -L / 2 + L * (i + 1) / m; prism(rect(a, b, bz, bz + 1.75), .035, M2, "oak", np.ones(3) * U(.8, 1.05), .008, grain=1, hull=False)
        window(M2, 0, .55, bz + .75, bz + 1.35, .95)
    shingles(-1, bx - 1.05, bx + 1.05, bz + 2.0, .28, bw / 2, .35, y0=by, sag=0, step=.3); shingles(1, bx - 1.05, bx + 1.05, bz + 2.0, .28, bw / 2, .35, y0=by, sag=0, step=.3); ridge(bx - 1.05, bx + 1.05, bz + 2.0, 0, by, .16)
    log((bx + .95, by - .5, bz + .2), (bx + .95, by - .5, bz + 3.4), .06, .06, "brown", 1.2, up=(0, 1, 0)); colour([([(bx + .95 + .22 * i, by - .5 + .07 * math.sin(i * 1.3), bz + 3.3 - .04 * i), (bx + .95 + .22 * (i + 1), by - .5 + .07 * math.sin((i + 1) * 1.3), bz + 3.26 - .04 * i), (bx + .95 + .22 * (i + 1), by - .5 + .07 * math.sin((i + 1) * 1.3), bz + 2.74 + .02 * i), (bx + .95 + .22 * i, by - .5 + .07 * math.sin(i * 1.3), bz + 2.72 + .02 * i)], np.array([.60, .50, .34])) for i in range(4)], "leaf")
    if not lod(): lathe([(.13, 0), (.13, 1.5)], frame((-1.4, 1.6, zt + R0 * .8), (1, 0, 0), (0, 1, 0)), 10, "iron", .9); lathe([(.24, 0), (.02, .26)], frame((-1.4, 1.6, zt + R0 * .8 + 1.6), (1, 0, 0), (0, 1, 0)), 10, "iron", 1.)
    # медный котёл сбоку
    x, y, r = -w / 2 - 1.0, -.6, .62; M3 = frame((x, y - 1.25, 1.25), (1, 0, 0), (0, 0, 1)); M3 = frame((x, y + 1.25, 1.25), (0, 0, 1), (1, 0, 0)) if False else frame((x, y - 1.25, 1.25), (0, 0, 1), (1, 0, 0)); L = 2.5
    with outline(.014): lathe([(.05, -.16), (.42, -.10), (r, .04), (r, L - .04), (.42, L + .10), (.05, L + .16)], M3, 20, "copper", 1.05, 1.2, smooth=True)
    for q in (.12, .85, 1.65, 2.38): lathe([(r + .015, q - .05), (r + .022, q + .05)], M3, 20, "brass" if .5 < q < 2 else "copper", 1.05, 1.2, cap=False, hull=False)
    for q in (-.75, .75): cbox((1.1, .22, .7), (x, y + q, .35), "mason", 1.); 
    pipe([(x, y - .8, 1.85), (x, y - .8, 3.0), (x + .5, y - .8, 3.35), (x + .5, y - .8, 4.4)] if False else [(x, y - .8, 1.85), (x, y - .8, 4.3)], .13, "iron", .1, 10, flange=(True, False)); pipe([(x, y + .5, 1.86), (x, y + .5, 2.3), (-w / 2 + .1, y + .5, 2.3)], .07, "copper", .12, 8); pipe([(x + .3, y - .2, 1.8), (x + .3, y - .2, 2.15), (-w / 2 + .1, y - .2, 2.15)], .05, "brass", .1, 8)
    if not lod():
        colour([(ap(frame((x, y - 1.25 - .115, 1.20), (1, 0, 0), (0, 0, 1)), [(-.2, -.12, .02), (.2, -.12, .02), (.2, .12, .02), (-.2, .12, .02)]), np.array([1, .38, .06]))], "glow"); [cbox((.03, .03, .3), (x - .16 + .08 * i, y - 1.39, 1.20), "iron", .7, c=0) for i in range(5)]
        barrel(-w / 2 - .5, d / 2 - .8); crate(-w / 2 - 1.2, d / 2 - .7, 0, .6, 10); crate(-w / 2 - 1.15, d / 2 - .72, .6, .45, -12)
    LAMPS.append(((x, y - 1.9, 1.1), (1, .42, .12), 22000, 5., False)); solid((x, y, .95), (1.3, 2.9, 1.9)); solid((-w / 2 - .85, d / 2 - .75, .5), (1.4, .7, 1.)); solid((0, 0, zt / 2), (w + .1, d + .1, zt)); solid((0, 0, zt + 1.2), (w * .8, d, 2.6)); solid((gx, -d / 2 - gd / 2, gz + .5), (gw, gd, 1.6))
def tower():
    """Высокий узкий дом с картинки 3: два этажа фахверка, острая крыша, балкончик, лебёдка с ведром."""
    w, d, z0, H = 4.6, 4.8, .5, 2.7; node("tower"); zt = z0 + H; o = .35; zu = zt + .22; H2 = 2.6; zr = zu + H2; h = 3.6; S_ = sides(w, d); T_ = sides(w + 2 * o, d + 2 * o); W2, D2 = w + 2 * o, d + 2 * o
    for n, wins in (("front", [(1.35, .75, z0 + .95, z0 + 1.9)]), ("back", [(0, .8, z0 + .95, z0 + 1.9)]), ("right", [(0, .8, z0 + .95, z0 + 1.9)]), ("left", [(0, .8, z0 + .95, z0 + 1.9)])):
        M = S_[n]; L = w if n in ("front", "back") else d; stones(M, -L / 2, L / 2, -.4, z0 + .03, w=.07); q = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; frame_wall(M, -L / 2, L / 2, z0, zt, q, posts=(.7,) if n == "front" else (-.75, .75), braces=[] if n == "front" else [((-L / 2 + .15, z0 + .3), (-.85, zt - .2), -.08), ((L / 2 - .15, z0 + .3), (.85, zt - .2), .08)]); [window(M, *u, 0, (1, 2), lead=True) for u in wins]
    door(S_["front"], -.55, .98, z0, 2.05, 0); steps(-.55, -d / 2 - .08, 2, 1.4, z0); bracket_lantern(S_["front"], .35, z0 + 1.7, .85)
    q = np.array([(-W2 / 2, -D2 / 2, zt + .2), (W2 / 2, -D2 / 2, zt + .2), (W2 / 2, D2 / 2, zt + .2), (-W2 / 2, D2 / 2, zt + .2)])[::-1]; flat([(q, Tex("brown", 1.).at([0, 3, 3, 0], [0, 0, .5, .5]), tone("brown", .6))], matof("brown"), False)
    if not lod():
        for i in range(7): x = -w / 2 + .1 + (w - .2) * i / 6; [log((x, s * (d / 2 - .1), zt + .10), (x, s * (D2 / 2 + .05), zt + .10), .15, .18, "brown", 1.2) for s in (-1, 1)]
    for n, wins in (("front", [(0, .9, zu + .8, zu + 1.95)]), ("back", [(0, .9, zu + .8, zu + 1.95)]), ("right", [(-1.2, .8, zu + .8, zu + 1.95), (1.2, .8, zu + .8, zu + 1.95)]), ("left", [(-1.2, .8, zu + .8, zu + 1.95), (1.2, .8, zu + .8, zu + 1.95)])):
        M = T_[n]; L = W2 if n in ("front", "back") else D2; q = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; e = L / 2; frame_wall(M, -e, e, zu, zr, q, posts=[u + s * (k / 2 + .10) for u, k, *_ in wins for s in (-1, 1)], braces=[((-e + .15, zu + .2), (-e + .85, zr - .2), -.1), ((e - .15, zu + .2), (e - .85, zr - .2), .1)] if len(wins) == 1 else []); [window(M, *u, 0, (1, 2), lead=True, flowers=n == "front") for u in wins]
    half = W2 / 2; fronton(T_["front"], half, zr, h - .06, [(0, .8, zr + .7, zr + 1.7)]); window(T_["front"], 0, .8, zr + .7, zr + 1.7, .95); fronton(T_["back"], half, zr, h - .06); x0, x1 = -D2 / 2 - .7, D2 / 2 + .5
    turned(lambda: (shingles(-1, x0, x1, zr + h, h, half, .55, sag=-.12, moss=4), shingles(1, x0, x1, zr + h, h, half, .55, sag=-.12, moss=4), ridge(x0, x1, zr + h, -.12), gable_boards(x0, x1, zr + h, h, half, .55)))
    chimney(1.2, 1.4, zr + 1.4, zr + h + .5, .7)
    # лебёдка
    x = W2 / 2; y = -1.0; log((x, y, zt - .6), (x, y, zu + 1.2), .16, .16, "brown", 1.2, up=(0, 1, 0)); log((x - .1, y, zu + 1.15), (x + 1.7, y, zu + 1.15), .15, .17, "brown", 1.25); log((x, y, zu + .35), (x + .95, y, zu + 1.08), .10, .12, "brown", 1.2)
    if not lod(): tube([(x + 1.5, y, zu + 1.1), (x + 1.5, y, 1.5)], .014, "canvas", 5, .8); bucket(x + 1.5, y, 1.08); barrel(x + .6, .6); crate(x + .65, 1.35, 0, .55, 12); log((x + .1, 2.2, 0), (x - .25, 2.2, 3.0), .07, .07) if False else ladder((x + .55, 2.1, 0), (x - .25, 2.1, 3.1))
    solid((0, 0, zt / 2), (w + .1, d + .1, zt)); solid((x + .6, 1.0, .45), (.7, 1.5, .9)); solid((0, 0, zt + 1.4), (W2, D2, 2.8))
def bucket(x, y, z, s=1.): M = frame((x, y, z), (1, 0, 0), (0, 1, 0)); lathe([(.12 * s, 0), (.16 * s, .28 * s)], M, 10, "oak", .9, .3); [lathe([(r * s + .008, h * s), (r * s + .010, (h + .035) * s)], M, 10, "iron", 1., cap=False, hull=False) for r, h in ((.127, .03), (.152, .20))]; tube([(x - .16 * s, y, z + .27 * s), (x - .1 * s, y, z + .42 * s), (x + .1 * s, y, z + .42 * s), (x + .16 * s, y, z + .27 * s)], .009, "iron", 4)
def ladder(a, b, w=.42, n=None):
    a, b = V(*a), V(*b); n = n or round(np.linalg.norm(b - a) / .32); side = V(0, 1, 0) * w / 2
    for s in (-1, 1): log(a + side * s, b + side * s, .06, .08, "brown", 1.25)
    for i in range(1, n): p = a + (b - a) * i / n; tube([p - side, p + side], .026, "oak", 6, 1.05)
def cabin():
    """Дощатый дом с картинки 1: два этажа из досок, балкон с лесенкой сбоку."""
    w, d, z0, H = 5.6, 5.2, .45, 2.4; node("cabin"); zt = z0 + H; H2 = 2.1; zr = zt + H2; h = 2.1; S_ = sides(w, d)
    for n, wins in (("front", [(1.5, .85, z0 + .85, z0 + 1.7), (-1.4, .8, zt + .7, zt + 1.5), (1.3, .8, zt + .7, zt + 1.5)]), ("back", [(0, .8, z0 + .9, z0 + 1.7)]), ("right", [(1.2, .8, z0 + .9, z0 + 1.7)]), ("left", [(-1.2, .8, z0 + .9, z0 + 1.7), (0, .8, zt + .7, zt + 1.5)])):
        M = S_[n]; L = w if n in ("front", "back") else d; q = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; stones(M, -L / 2, L / 2, -.4, z0 + .02, w=.05)
        if lod(): daub(M, -L / 2, L / 2, z0, zr, q, "oak", .92)
        else:
            for a, b, lo, hi, _ in cells(-L / 2, L / 2, z0, zt, q, .22): prism(rect(a, b, lo, hi), .035, M, "oak", np.ones(3) * U(.76, 1.) * tint(), .008, grain=1, hull=False, w0=-.02)
            for a, b, lo, hi, _ in cells(z0 * 0 + zt, zr, -L / 2, L / 2, [(c, e, a_, b_) for a_, b_, c, e in q], .24): prism(rect(lo, hi, a, b), .035, M, "brown", np.ones(3) * U(.95, 1.25) * tint(), .008, grain=0, hull=False, w0=-.02)
        bar(M, (-L / 2, zt), (L / 2, zt), .2, .07, 1.2); [bar(M, (s * (L / 2 - .08), z0), (s * (L / 2 - .08), zr), .18, .05, 1.2) for s in (-1, 1)]; [window(M, *u, 0, (1, 1), shutters=n == "front" and u[2] < zt) for u in wins]
    door(S_["front"], -.7, 1.0, z0, 2.0, 0); steps(-.7, -d / 2 - .08, 2, 1.5, z0); bracket_lantern(S_["front"], .3, z0 + 1.65, .85)
    x0, x1 = -w / 2 - .5, w / 2 + .5; shingles(-1, x0, x1, zr + h, h, d / 2, .55, sag=.12, moss=5); shingles(1, x0, x1, zr + h, h, d / 2, .55, sag=.12, moss=5); ridge(x0, x1, zr + h, .12); gable_boards(x0, x1, zr + h, h, d / 2, .55)
    for n in ("right", "left"): fronton(S_[n], d / 2, zr, h - .05, kind="planks")
    chimney(-1.4, .6, zr + .7, zr + h + .7, .62)
    # балкон справа
    x = w / 2; by = 1.25; y0, y1 = -1.8, 1.0; cbox((by, y1 - y0, .10), (x + by / 2, (y0 + y1) / 2, zt + .05), "oak", .9); M = S_["right"]; door(M, -.4, .85, zt + .1, 1.85, 0)
    for y in (y0 + .06, y1 - .06): log((x + by - .07, y, 0), (x + by - .07, y, zt + 1.1), .13, .13, "brown", 1.2, up=(0, 1, 0)); log((x, y, zt + 1.05), (x + by, y, zt + 1.05), .08, .08); solid((x + by - .07, y, 1.4), (.15, .15, 2.8))
    log((x + by - .07, y0, zt + 1.05), (x + by - .07, y1, zt + 1.05), .09, .09)
    if not lod(): [cbox((.045, .045, .95), (x + by - .07, y0 + .1 + (y1 - y0 - .2) * t, zt + .55), "brown", 1.2, hull=False, c=.006) for t in np.linspace(.08, .92, 11)]; ladder((x + by + .75, .2, 0), (x + by - .02, .2, zt + .1)); barrel(x + .45, -1.3); crate(x + .5, .5, 0, .55, 7); [tube([(x + .15, 1.55 + .19 * (k % 4) + (.1 if k > 3 else 0), .1 + .17 * (k // 4)), (x + 1.1, 1.55 + .19 * (k % 4) + (.1 if k > 3 else 0), .1 + .17 * (k // 4))], .09, "brown", 7, U(.9, 1.25)) for k in range(7)]
    solid((0, 0, zr / 2), (w + .1, d + .1, zr)); solid((x + .5, -.4, .4), (.7, 2.4, .8)); solid((x + .62, 1.85, .25), (1.0, .85, .5)); solid((x + by / 2, (y0 + y1) / 2, zt + .05), (by, y1 - y0, .14))
def mill():
    """Водяная мельница: каменный низ, доски, солома. Колесо — отдельно (mill_wheel), справа по +x."""
    w, d, z0, H, h = 6.4, 5.6, 1.1, 2.6, 2.9; node("mill"); zt = z0 + H; S_ = sides(w, d)
    for n, wins in (("front", [(1.7, .85, z0 + .9, z0 + 1.8), (-1.9, .85, z0 + .9, z0 + 1.8)]), ("back", [(1.2, .85, z0 + .9, z0 + 1.8)]), ("right", []), ("left", [(0, .85, z0 + .9, z0 + 1.8)])):
        M = S_[n]; L = w if n in ("front", "back") else d; q = [(u - k / 2, u + k / 2, a, b) for u, k, a, b in wins]; stones(M, -L / 2 - .1, L / 2 + .1, -1.6, z0 + .03, w=.12); frame_wall(M, -L / 2, L / 2, z0, zt, q, posts=(-.8, .8) if n in ("front",) else (0.,) if not wins or n == "back" else (-.9, .9), braces=[((-L / 2 + .15, z0 + .25), (-L / 2 + .7, zt - .15), -.1), ((L / 2 - .15, z0 + .25), (L / 2 - .7, zt - .15), .1)] if n != "front" else []); [window(M, *u, 0, (1, 2)) for u in wins]
    door(S_["front"], 0, 1.05, z0, 2.05, .9); steps(0, -d / 2 - .14, 5, 1.6, z0, .28); bracket_lantern(S_["front"], .95, z0 + 1.7, .9)
    x0, x1 = -w / 2 - .6, w / 2 + .7; thatch(-1, x0, x1, zt + h, h, d / 2, .65, tiers=6); thatch(1, x0, x1, zt + h, h, d / 2, .65, tiers=6); ridge_thatch(x0 - .05, x1 + .05, zt + h)
    for n in ("right", "left"): fronton(S_[n], d / 2, zt, h - .06, [(0, .7, zt + .7, zt + 1.5)], "planks"); window(S_[n], 0, .7, zt + .7, zt + 1.5, .95)
    for x in (x0 + .14, x1 - .14): [log((x, s * .02, zt + h - .1), (x, s * (d / 2 + .55), zt - .62), .10, .18, "brown", 1.2) for s in (-1, 1)]
    chimney(-1.6, .9, zt + .9, zt + h + .7, .75); log((w / 2 - .2, 0, .35), (w / 2 + 1.6, 0, .35), .24, .24, "brown", 1.1); solid((0, 0, zt / 2 - .5), (w + .2, d + .2, zt + 1.))
    lod() or [sack(-2.5 + .5 * i, -d / 2 - .5 - .1 * (i % 2)) for i in range(3)]; solid((-2.0, -d / 2 - .5, .25), (1.6, .6, .5))
def mill_wheel():
    """Колесо мельницы: ось x, центр в начале координат."""
    node("mill_wheel"); r, w = 2.15, .95; n = 12; M = frame((-w / 2, 0, 0), (0, 1, 0), (0, 0, 1)); a = np.arange(25) * 2 * math.pi / 24
    for s in (-1, 1):
        with outline(.012): sweep(np.array([(s * w / 2, r * math.cos(x), r * math.sin(x)) for x in (a if not lod() else a[::3])]), (1, 0, 0), .10, .24, "brown", 1.15)
        for i in range(6): x = i * math.pi / 3; log((s * w / 2, .2 * math.cos(x), .2 * math.sin(x)), (s * w / 2, r * math.cos(x), r * math.sin(x)), .11, .13, "brown", 1.2, up=(1, 0, 0))
    lathe([(.24, 0), (.24, w + .3)], frame((-w / 2 - .15, 0, 0), (0, 1, 0), (0, 0, 1)), 10, "brown", 1.1)
    for i in range(n): x = i * 2 * math.pi / n; A = np.stack([V(1, 0, 0), V(0, math.cos(x), math.sin(x)), V(0, -math.sin(x), math.cos(x))], 1); cbox((w, .55, .05), V(0, (r + .06) * math.cos(x), (r + .06) * math.sin(x)), "oak", U(.7, .9), rot=A)
def hayshed():
    """Навес с сеном."""
    node("hayshed"); w, d = 5.4, 4.2; P = [(x, y) for x in (-w / 2, 0, w / 2) for y in (-d / 2, d / 2)]; h = 1.7; zt = 2.5
    for x, y in P: log((x, y, -.3), (x, y, zt), .18, .18, "brown", 1.2, up=(0, 1, 0)); solid((x, y, 1.2), (.2, .2, 2.6)); s = -1 if y > 0 else 1; log((x, y, zt - .7), (x, y + s * .65, zt - .05), .09, .10)
    for s in (-1, 1): log((-w / 2 - .2, s * d / 2, zt), (w / 2 + .2, s * d / 2, zt), .18, .2)
    for x in (-w / 2, 0, w / 2): log((x, -d / 2 - .1, zt + .02), (x, d / 2 + .1, zt + .02), .14, .17)
    x0, x1 = -w / 2 - .5, w / 2 + .5; thatch(-1, x0, x1, zt + h + .1, h, d / 2, .5, tiers=4); thatch(1, x0, x1, zt + h + .1, h, d / 2, .5, tiers=4); ridge_thatch(x0 - .05, x1 + .05, zt + h + .1)
    haypile(-1.3, .7, 1.35, 1.7); haypile(1.2, .9, 1.15, 1.3); solid((-.1, .8, .6), (4.6, 2.2, 1.2)); lod() or [cbox((.95, .55, .5), (1.6 - .1 * k, -.9 + .02 * k, .25 + .5 * k), "thatch", .95, c=.04) for k in range(2)]
def haypile(x, y, r, h, tiers=5):
    """Копна: лохматые ярусы соломы."""
    n = 8 if lod() else 16; k = 2 if lod() else tiers; f = lambda t: r * (1 - t**2.2)**.55
    for i in range(k):
        t0, t1 = i / k, (i + 1) / k; z0, z1 = h * t0 - .04, min(h, h * t1 + .12); r0, r1 = f(t0) * 1.06, f(min(.985, t1 + .03)) * .92; G = []; a = np.arange(n + 1) * 2 * math.pi / n + i * .3; j = [U(-.05, .05) for _ in range(n)]; j.append(j[0]); q = [U(-.10, .05) for _ in range(n)]; q.append(q[0])
        for e in range(n):
            X = Tex("thatch", .4); P = [(x + (r0 + j[e]) * math.cos(a[e]), y + (r0 + j[e]) * math.sin(a[e]), z0 + q[e] * (i > 0)), (x + (r0 + j[e + 1]) * math.cos(a[e + 1]), y + (r0 + j[e + 1]) * math.sin(a[e + 1]), z0 + q[e + 1] * (i > 0)), (x + r1 * math.cos(a[e + 1]), y + r1 * math.sin(a[e + 1]), z1), (x + r1 * math.cos(a[e]), y + r1 * math.sin(a[e]), z1)]; G.append((np.array(P), X.at([.6, .6, 0, 0], [0, .4, .4, 0]), tone("thatch", U(.82, 1.08) * (.8 + .25 * t1))))
        flat(G, matof("thatch"), False)
    flat([(np.array([(x + .5 * r * math.cos(a), y + .5 * r * math.sin(a), h - .03) for a in np.arange(8) * math.pi / 4]), Tex('thatch', .5).at(np.zeros(8), np.linspace(0, .4, 8)), tone('thatch', 1.05))], matof('thatch'), False)
    if not lod(): log((x, y, h - .3), (x + .04, y, h + .4), .05, .05, "brown", 1.2, up=(0, 1, 0))
