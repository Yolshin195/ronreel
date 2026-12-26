"""Части домов деревни: стены с проёмами, балки фахверка, окна, двери, крыши из дранки и соломы, кладка.
Оси рецепта: x вправо, y назад, z вверх; фасад смотрит на -y. Наружу (Bevy): (x, z, -y)."""
import math
import numpy as np
import mesh
from mesh import *
lin = lambda h: np.array([(lambda x: x / 12.92 if x <= .04045 else ((x + .055) / 1.055)**2.4)(int(h[i:i + 2], 16) / 255) for i in (1, 3, 5)])
U = lambda a, b: mesh.R.uniform(a, b)
Z3 = np.zeros((3, 2)); lod = lambda: mesh.LOD
SOLID = []                                                # коробки столкновений модели: (центр, размер, поворот вокруг вертикали)
def solid(c, s, yaw=0): SOLID.append((tuple(c), tuple(s), yaw))
def tint(k=.05): return np.array([U(1 - k, 1 + k), 1, U(1 - k, 1 + k)])
def colour(polys, mat="matte"):
    """[(точки, цвет #rrggbb или тройка)] гранями без листа"""
    flat([(p, np.zeros((len(p), 2)), lin(c) if isinstance(c, str) else c) for p, c in polys], mat, False)
def sides(w, d, x=0, y=0, z=0):
    return dict(front=frame((x, y - d / 2, z), (1, 0, 0), (0, 0, 1)), back=frame((x, y + d / 2, z), (-1, 0, 0), (0, 0, 1)), right=frame((x + w / 2, y, z), (0, 1, 0), (0, 0, 1)), left=frame((x - w / 2, y, z), (0, -1, 0), (0, 0, 1)))
def inner(M, t):
    """та же стена изнутри: u зеркально, плоскость на t глубже"""
    m = M.copy(); m[:3, 0] *= -1; m[:3, 2] *= -1; m[:3, 3] = M[:3, 3] - M[:3, 2] * t; return m
def cells(u0, u1, v0, v1, holes, step=9.):
    cu = sorted({u0, u1, *[x for h in holes for x in h[:2] if u0 < x < u1]}); E = [u0]
    for a, b in zip(cu, cu[1:]): n = max(1, round((b - a) / step)); E += [a + (b - a) * k / n for k in range(1, n + 1)]
    for a, b in zip(E, E[1:]):
        m = (a + b) / 2; seg = [(v0, v1)]
        for h in holes:
            if h[0] < m < h[1]: seg = [s for lo, hi in seg for s in ((lo, min(hi, h[2])), (max(lo, h[3]), hi)) if s[1] - s[0] > .012]
        for lo, hi in seg: yield a, b, lo, hi, hi == v1
def daub(M, u0, u1, v0, v1, holes=(), row="plaster", t=.80, top=None, w=0., step=1.6):
    """Ровная стена (побелка). top(u) — скошенный верх под фронтон."""
    G = []; brk = [] if top is None else [0.]
    for a, b, lo, hi, last in cells(u0, u1, v0, v1, list(holes) + [(x, x, 0, 0) for x in brk], step if not lod() else 9.):
        if last and top is not None:
            ha, hb = top(a), top(b); p = [(a, lo), (b, lo)] + ([(b, hb)] if hb > lo + .01 else []) + ([(a, ha)] if ha > lo + .01 else [])
        else: p = [(a, lo), (b, lo), (b, hi), (a, hi)]
        if len(p) < 3: continue
        q = np.array(p); X = Tex(row, min(1.6, np.ptp(q[:, 1]))); G.append((ap(M, np.c_[q, np.full(len(q), w)]), X.at(q[:, 0] - a, q[:, 1] - lo), tone(row, t * U(.95, 1.05))))
    flat(G, matof(row), False)
BAND = 250 / PPM
def stones(M, u0, u1, v0, v1, holes=(), t=1., w=0., wave=True):
    """Каменная кладка: полосы по 0,52 м, рисунок кладки с листа."""
    y, h = ROWS["mason"]; G = []; n = max(1, math.ceil((v1 - v0) / BAND - .02))
    if lod(): daub(M, u0, u1, v0, v1, holes, "mason", t, w=w); return
    for i in range(n):
        a0 = v0 + BAND * i; b0 = min(v1, a0 + BAND); o = U(0, 1)
        for a, b, lo, hi, _ in cells(u0, u1, a0, b0, holes, 1.4):
            q = np.array([(a, lo), (b, lo), (b, hi), (a, hi)]); uv = np.stack([(q[:, 0] - u0) * PPM / S + o, (y + 1.5 + (1 - (q[:, 1] - a0) / BAND) * (h - 3)) / S], -1); G.append((ap(M, np.c_[q, np.full(4, w)]), uv, np.ones(3) * t * U(.94, 1.06)))
    flat(G, "paint", False)
def stone_box(x0, x1, y0, y1, z0, z1, t=1., cap=None):
    for M, L in ((frame(((x0 + x1) / 2, y0, 0), (1, 0, 0), (0, 0, 1)), x1 - x0), (frame(((x0 + x1) / 2, y1, 0), (-1, 0, 0), (0, 0, 1)), x1 - x0), (frame((x1, (y0 + y1) / 2, 0), (0, 1, 0), (0, 0, 1)), y1 - y0), (frame((x0, (y0 + y1) / 2, 0), (0, -1, 0), (0, 0, 1)), y1 - y0)): stones(M, -L / 2, L / 2, z0, z1, t=t)
    if cap is not None: flat([(np.array([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]), Tex("mason", .3).at([0, x1 - x0, x1 - x0, 0], [0, 0, .3, .3]), np.ones(3) * cap * (AVG["mason"] if lod() else 1))], matof("mason"), False)
def rock(at, r, t=1., squash=(1.2, 1, .7), moss=False):
    """Валун: гранёный, с мшистой макушкой."""
    ball(at, r, "mason", t, 1, squash, .16, True)
    if moss and not lod(): ball((at[0], at[1], at[2] + r * squash[2] * .30), r * .86, "leaf", 1, 1, (squash[0], squash[1], squash[2] * .92), .12, True)
_b = mesh.ball
def ball(at, rad, row, t=1., *a, **k):
    if row != "leaf": return _b(at, rad, row, t, *a, **k)
    n = len(mesh.CUR.buf); _b(at, rad, "oak", 1., *a, **{**k}); g = mesh.CUR.buf[n:]; del mesh.CUR.buf[n:]
    for e in g:
        if e[0] == "ink": continue
        c = lin("#5f8a34") * (1 if np.isscalar(t) else 1) if np.isscalar(t) else np.asarray(t); f = np.repeat([U(.8, 1.2) for _ in range(len(e[1]) // 3 + 1)], 3)[:len(e[1])]; mesh.CUR.buf.append(("leaf", e[1], e[2], e[3], c * f[:, None], e[5]))
def log(a, b, w=.16, h=.10, row="brown", t=1.1, up=None, c=.012, ink=.010, **k):
    with outline(ink): beam(a, b, w, h, row, t * U(.93, 1.07), up=up if up is not None else (0, 0, 1), c=c, **k)
def bar(M, a, b, w=.16, out=.035, t=1.12, row="brown"):
    """Балка фахверка на стене: от (u, v) до (u, v)."""
    if lod():
        a, b = np.array(a, float), np.array(b, float); d = nrm(b - a); n = V(-d[1], d[0]) * w / 2; flat([(ap(M, np.c_[[a - n, b - n, b + n, a + n], np.full(4, out)]), np.zeros((4, 2)), tone(row, t))], "matte", False); return
    A, B = ap(M, [(*a, out - .03), (*b, out - .03)]); log(A, B, w, .06 + out, row, t, up=M[:3, 2])
def curve(M, a, b, bow, w=.13, out=.032, t=1.15):
    """Гнутый раскос."""
    a, b = np.array(a, float), np.array(b, float); d = b - a; n = nrm(V(-d[1], d[0])); k = np.linspace(0, 1, 3 if lod() else 6); q = a + d * k[:, None] + n * (bow * 4 * k * (1 - k))[:, None]
    if lod(): [bar(M, p, r, w, out, t) for p, r in zip(q, q[1:])]; return
    with outline(.009): sweep(ap(M, np.c_[q, np.full(len(q), out - .02)]), M[:3, 2], .07, w, "brown", t * U(.94, 1.06), .010)
WARM = (np.array([1.0, .60, .20]), np.array([.80, .31, .07]))
def pane(M, pts, w, k=1.):
    """Тёплое стекло: ярче к середине."""
    p = np.asarray(pts, float); m = p.mean(0) - np.array([0, .12 * np.ptp(p[:, 1])]); n = len(p); P = np.r_[p, [m]]; C = np.r_[np.tile(WARM[1] * k, (n, 1)), [WARM[0] * k]]; add(ap(M, np.c_[P, np.full(n + 1, w)]), np.tile(M[:3, 2], (n + 1, 1)), np.zeros((n + 1, 2)), C, [(i, (i + 1) % n, n) for i in range(n)], "glow", False)
def arc(u, w, v0, v1, k=.5, n=6):
    """контур проёма со скруглённым верхом (k — доля полуширины)"""
    r = w / 2; h = r * k; a = np.linspace(0, math.pi, (3 if lod() else n) + 1); return [(u - r, v0), (u + r, v0)] + [(u + r * math.cos(x), v1 - h + h * math.sin(x)) for x in a]
def spandrel(M, u, w, v0, v1, k, z=-.004, row="plaster", t=.80):
    """Стена над скруглённым верхом проёма: дыра в стене прямоугольная, углы закрываем."""
    r = w / 2; h = r * k; a = np.linspace(0, math.pi / 2, 3 if lod() else 5); G = []
    for s in (-1, 1):
        q = [(u + s * r, v1)] + [(u + s * r * math.cos(x), v1 - h + h * math.sin(x)) for x in a]; q = q[::-1] if s < 0 else q; p = np.array(q); G.append((ap(M, np.c_[p, np.full(len(p), z)])[::-1], Tex(row, .5).at(np.abs(p[:, 0] - u), v1 - p[:, 1])[::-1], tone(row, t))); G.append((G[-1][0][::-1], G[-1][1][::-1], G[-1][2]))
    flat(G, matof(row), False)
def window(M, u, w, v0, v1, round=0., cross=(1, 1), flowers=False, shutters=False, lead=False, inside=None):
    """Окно: рама, переплёт, подоконник, тёплый свет. inside — глубина стены: рама и свет дня изнутри."""
    P = arc(u, w, v0, v1, round) if round else rect(u - w / 2, u + w / 2, v0, v1); pane(M, P, .012 if lod() else -.02); round and spandrel(M, u, w, v0, v1, round)
    if lod():
        for s in (-1, 1): bar(M, (u + s * w / 2, v0), (u + s * w / 2, v1), .08, .03, 1.2)
        return
    R3 = M[:3, :3]
    def b(su, sv, sw, cu, cv, cw, t=1.1, row="brown", **k): cbox((su, sv, sw), ap(M, [[cu, cv, cw]])[0], row, t, rot=R3, c=.008, **k)
    if inside: 
        I = inner(M, inside); round and spandrel(I, -u, w, v0, v1, round); q = [(-x, y) for x, y in P][::-1]; colour([(ap(I, np.c_[q, np.full(len(q), .012)]), np.array([.30, .20, .30]))], "glow"); 
        for s in (-1, 1): cbox((.07, v1 - v0 + .1, .05), ap(I, [[-u + s * w / 2, (v0 + v1) / 2, .02]])[0], "brown", 1.2, rot=I[:3, :3], hull=False)
        for v in (v0 - .02, v1 + .02, (v0 + v1) / 2): cbox((w + .1, .06, .05), ap(I, [[-u, v, .02]])[0], "brown", 1.2, rot=I[:3, :3], hull=False)
        cbox((.04, v1 - v0, .03), ap(I, [[-u, (v0 + v1) / 2, .02]])[0], "brown", 1.2, rot=I[:3, :3], hull=False)
    m = (v0 + v1) / 2
    if round:
        a = np.linspace(0, math.pi, 9); h = w / 2 * round; r = w / 2 + .03; Q = [(u + r, v0)] + [(u + r * math.cos(x), v1 - h + (h + .03) * math.sin(x)) for x in a] + [(u - r, v0)]
        with outline(.009): sweep(ap(M, np.c_[Q, np.full(len(Q), .015)]), M[:3, 2], .09, .085, "oak", .95, .010)
    else:
        with outline(.009):
            for s in (-1, 1): b(.085, v1 - v0 + .08, .09, u + s * (w / 2 + .03), m, .015)
            b(w + .22, .10, .11, u, v1 + .05, .02, 1.2)
    with outline(.009): b(w + .24, .075, .17, u, v0 - .04, .055, 1.2)
    n, k = cross
    if lead:
        for s in (-1, 1):
            for x in np.arange(-w, w, .19): 
                p = [q for q in clip([(x, v0), (x + (v1 - v0), v1)] if s > 0 else [(x, v1), (x + (v1 - v0), v0)], 0, -w / 2, w / 2)] if False else None
                t0, t1 = max(0, (-w / 2 - x) / (v1 - v0)), min(1, (w / 2 - x) / (v1 - v0))
                if t1 - t0 > .06: y = lambda t: v0 + (v1 - v0) * (t if s > 0 else 1 - t); beam(*ap(M, [(u + x + (v1 - v0) * t0, y(t0), -.008), (u + x + (v1 - v0) * t1, y(t1), -.008)]), .014, .012, "iron", .5, up=M[:3, 2], c=0, hull=False)
    else:
        for i in range(1, n + 1): b(.032, v1 - v0 - .01, .035, u - w / 2 + w * i / (n + 1), m, -.002, 1.2, hull=False)
        for i in range(1, k + 1): b(w, .030, .033, u, v0 + (v1 - v0) * i / (k + 1), -.002, 1.2, hull=False)
    if shutters:
        for s in (-1, 1):
            c = u + s * (w / 2 + .09 + w * .27); q = w * .5; 
            with outline(.008): b(q, v1 - v0, .035, c, m, .04, 1.0)
            for v in (v0 + .12, v1 - .12): b(q - .02, .07, .02, c, v, .066, 1.35, hull=False)
            for x in (-q / 6, q / 6): b(.010, v1 - v0 - .02, .006, c + x, m, .058, .35, hull=False)
    if flowers: flowerbox(ap(M, [[u, v0 - .16, .20]])[0], w + .10, R3)
PETALS = ("#e0607a", "#f2a65a", "#f3e3c0", "#b57ad0", "#e8c24a", "#d8433a")
def bloom(p, s=.05, c=None):
    """Цветок: четыре лепестка вверх."""
    p = np.asarray(p, float); c = lin(c or PETALS[mesh.R.randrange(6)]) * U(.8, 1.15); a = U(0, 3); q = [p + V(math.cos(a + k * 1.571) * s, math.sin(a + k * 1.571) * s, U(-.3, .3) * s) for k in range(4)]; colour([([q[0], q[1], q[2], q[3]], c)], "leaf")
def leaves(p, r, n, h=.16, cols=("#4c8a3c", "#6ba84c", "#3f7a40", "#86a850")):
    G = []
    for _ in range(n): a = U(0, 6.3); q = r * math.sqrt(U(0, 1)); o = V(p[0] + q * math.cos(a), p[1] + q * math.sin(a), p[2]); b = U(0, 6.3); w = U(.03, .06); l = V(math.cos(a), math.sin(a), 0) * h * U(.2, .7); G.append(([o - V(math.cos(b), math.sin(b), 0) * w, o + V(math.cos(b), math.sin(b), 0) * w, o + l + V(0, 0, h * U(.7, 1.3))], lin(cols[mesh.R.randrange(len(cols))]) * U(.8, 1.2)))
    colour(G, "leaf")
def flowerbox(at, w, R3):
    with outline(.008): cbox((w, .15, .19), at, "brown", 1.25, rot=R3, c=.01)
    for i in range(int(w / .10)): p = np.array(at) + R3 @ V(-w / 2 + .05 + .1 * i, .07, U(-.06, .06)); leaves(p, .05, 4, .14); bloom(p + V(0, 0, U(.10, .19)) + R3 @ V(0, 0, .05), U(.035, .05))
def straps_h(M, u0, u1, v, w=.07, wo=.03): strap(ap(M, [(u0, v, wo), (u1, v, wo)]), np.tile(M[:3, 2], (2, 1)), w, .010, riv=.2, rr=.012)
def door(M, u, w, v0, h, round=.9, hinge=None, lantern=True):
    """Дверь из досок с коваными петлями. hinge — отдельный узел «door» на петле справа, чтобы открывалась."""
    v1 = v0 + h; P = arc(u, w, v0, v1, round) if round else rect(u - w / 2, u + w / 2, v0, v1)
    if round: spandrel(M, u, w, v0, v1, round); hinge and spandrel(M, u, w, v0, v1, round, -.20)
    if lod(): flat([(ap(M, np.c_[P, np.full(len(P), .02)]), np.zeros((len(P), 2)), tone("oak", .7))], "matte", False)
    else:
        n = max(3, int(w / .17)); H = w / 2 * round; top = lambda x: v1 - H + H * math.sqrt(max(0, 1 - (x / (w / 2))**2)) if round else v1; home = mesh.CUR
        if hinge: node("door", ap(M, [[u + w / 2, v0, -.02]])[0])
        with outline(.009):
            for i in range(n):
                a, b = -w / 2 + .012 + (w - .024) * i / n, -w / 2 + .012 + (w - .024) * (i + 1) / n; p = [(u + a, v0 + .01), (u + b, v0 + .01), (u + b, top(b) - .01), (u + a, top(a) - .01)]; prism(p, .05, M, "oak", np.ones(3) * U(.72, .95) * tint(), .008, grain=1, w0=-.045, hull=True, back=bool(hinge))
        for v in (v0 + .32, v0 + h * .62):
            straps_h(M, u + w / 2 - .02, u - w * .28, v, .065, .006)
            if hinge: straps_h(inner(M, .045), -u - w / 2 + .02, -u + w * .28, v, .065, .002)
        for K, s in ((M, 1), (inner(M, .045), -1)) if hinge else ((M, 1),): lathe([(.05, 0), (.05, .012), (.03, .02)], frame(ap(K, [[s * (u - w * .36), v0 + h * .47, .006]])[0], K[:3, 0], K[:3, 1]), 8, "iron", 1); tube([ap(K, [[s * (u - w * .36) + .045 * math.cos(x), v0 + h * .47 - .05 + .05 * math.sin(x), .035]])[0] for x in np.linspace(0, 6.28, 8)], .009, "iron", 5)
        mesh.CUR = home
    if round:
        a = np.linspace(0, math.pi, 4 if lod() else 9); H = w / 2 * round; r = w / 2 + .07; Q = [(u + r, v0)] + [(u + r * math.cos(x), v1 - H + (H + .07) * math.sin(x)) for x in a] + [(u - r, v0)]
        if lod(): [bar(M, p, q, .14, .05) for p, q in zip(Q, Q[1:])]
        else:
            with outline(.011): sweep(ap(M, np.c_[Q, np.full(len(Q), .02)]), M[:3, 2], .14, .15, "brown", 1.25, .014)
    else:
        for s in (-1, 1): bar(M, (u + s * (w / 2 + .07), v0), (u + s * (w / 2 + .07), v1 + .14), .15, .06, 1.2)
        bar(M, (u - w / 2 - .2, v1 + .08), (u + w / 2 + .2, v1 + .08), .17, .07, 1.25)
def lantern(at, s=1., hang=.0):
    """Фонарь: кованая крышка, тёплое стекло. at — низ. hang — сколько цепочки над ним."""
    x, y, z = at
    if lod(): cbox((.2 * s, .2 * s, .3 * s), (x, y, z + .18 * s), "iron", 1); n = mesh.CUR.buf.pop() if False else None; colour([([(x - .09 * s, y + d * .101 * s, z + .05 * s), (x + .09 * s, y + d * .101 * s, z + .05 * s), (x + .09 * s, y + d * .101 * s, z + .28 * s), (x - .09 * s, y + d * .101 * s, z + .28 * s)], WARM[0]) for d in (-1, 1)] + [([(x + d * .101 * s, y - .09 * s, z + .05 * s), (x + d * .101 * s, y + .09 * s, z + .05 * s), (x + d * .101 * s, y + .09 * s, z + .28 * s), (x + d * .101 * s, y - .09 * s, z + .28 * s)], WARM[0]) for d in (-1, 1)], "glow"); return
    M = frame((x, y, z), (1, 0, 0), (0, 1, 0)); q = math.pi / 6
    lathe([(.05 * s, 0), (.10 * s, .02 * s), (.105 * s, .045 * s)], M, 6, "iron", .9, a0=q)
    lathe([(.082 * s, .045 * s), (.115 * s, .30 * s)], M, 6, "oak", 1, 0, hull=False, cap=False, mat="glow"); e = mesh.CUR.buf[-1]; h = (e[1][:, 2] - z) / s; e[4][:] = np.where((h < .1)[:, None], WARM[0], WARM[0] * .8 + WARM[1] * .2)
    lathe([(.135 * s, .30 * s), (.14 * s, .325 * s), (.06 * s, .42 * s), (.03 * s, .43 * s), (.03 * s, .47 * s)], M, 6, "iron", .85, a0=q)
    for k in range(6): a = k * math.pi / 3 + q; beam((x + .088 * s * math.cos(a), y + .088 * s * math.sin(a), z + .04 * s), (x + .121 * s * math.cos(a), y + .121 * s * math.sin(a), z + .31 * s), .014 * s, .014 * s, "iron", .7, c=0, hull=False)
    if hang: tube([(x, y, z + .46 * s), (x, y, z + .46 * s + hang)], .010, "iron", 4, hull=False)
def bracket_lantern(M, u, v, s=1., out=.42):
    """Фонарь на кованом кронштейне у стены."""
    p = ap(M, [[u, v, 0], [u, v, .05], [u, v + .16, .12], [u, v + .20, out * .7], [u, v + .12, out], [u, v + .02, out]])
    if not lod(): tube(p, .014, "iron", 5); lathe([(.07, 0), (.07, .02), (.03, .03)], frame(p[0], M[:3, 0], M[:3, 1]), 8, "iron", 1)
    q = p[-1]; lantern((q[0], q[1], q[2] - .47 * s), s)
def shingles(side, x0, x1, zr, h, run, ov, t=(.78, 1.1), sag=.0, step=.34, wide=(.24, .40), y0=0., moss=0, cut=None, rough=.02):
    """Скат из дранки. side ±1 по y, конёк вдоль x на высоте zr, скат опускается на h на длине run и ещё свес ov.
    cut(x, s) — True, где ската нет (слуховое окно). Чуть провисает: дом старый."""
    sl = math.atan2(h, run); L = math.hypot(h, run) + ov / math.cos(sl); cx, cw = (x0 + x1) / 2, (x1 - x0) / 2; ca, sa = math.cos(sl), math.sin(sl)
    def P(x, s, o=0.): k = 1 - ((x - cx) / cw)**2; return V(x, y0 + side * (s * ca + o * sa), zr - s * sa + o * ca - sag * k * (1 - .5 * s / L))
    if lod():
        G = [([P(x0, 0, .05), P(x1, 0, .05), P(x1, L, .05), P(x0, L, .05)][::1 if side < 0 else -1][::-1], tone("roof", 1.))]; G += [([P(x0, 0, 0), P(x1, 0, 0), P(x1, L, 0), P(x0, L, 0)][::1 if side < 0 else -1], tone("brown", .5))]; flat([(np.array(p), np.zeros((4, 2)), c) for p, c in G], "matte", False); return P, L
    G = []; n = max(3, round(L / step)); f = 1 if side < 0 else -1; k14 = lambda c: np.array(INK) * 1.0
    for i in range(n):
        s0, s1 = L * i / n - (.05 if i else 0), L * (i + 1) / n + .05; x = x0 + (U(-.2, 0))
        while x < x1 - .04:
            a = max(x, x0); w = U(*wide); b = min(x + w, x1); x += w
            if x1 - b < .09: b = x1; x = x1
            if b - a < .05: continue
            if cut and cut((a + b) / 2, (s0 + s1) / 2): continue
            r = s1 + U(-rough, rough); T0, T1 = .012, .055 + U(0, .014); g = .007; c = np.ones(3) * U(*t) * tint(.07); X = Tex("roof", w)
            q = [P(a + g, s0, T0), P(b - g, s0, T0), P(b - g, r, T1), P(a + g, r, T1)]; uv = X.at([0, 0, r - s0, r - s0], [0, b - a, b - a, 0]); e = [P(a + g, r, T1), P(b - g, r, T1), P(b - g, r, T1 - .042), P(a + g, r, T1 - .042)]
            G.append((np.array(q[::-f] if f > 0 else q), uv[::-f] if f > 0 else uv, c)); G.append((np.array(e[::-f] if f > 0 else e), uv[[3, 2, 2, 3]], np.array(INK) * 1.5))
            G.append((np.array([q[0], q[3], P(a + g, r, T1 - .05), P(a + g, s0, T0 - .02)][::-f] if f > 0 else [q[0], q[3], P(a + g, r, T1 - .05), P(a + g, s0, T0 - .02)]), uv[[0, 3, 3, 0]], np.array(INK) * 1.2))
    flat([(p, u, c) for p, u, c in G], "paint", False)
    # изнанка свеса
    q = [P(x0 + .02, 0, -.03), P(x1 - .02, 0, -.03), P(x1 - .02, L - .02, -.03), P(x0 + .02, L - .02, -.03)]; X = Tex("brown", 1.); flat([(np.array(q[::f] if f > 0 else q[::-1]), X.at([0, 1, 1, 0], [0, 0, 1, 1]), np.ones(3) * .62)], "paint", False)
    for _ in range(moss): mossy(P, U(x0 + .5, x1 - .5), U(L * .15, L * .95), U(.35, .9), cut, L, x0, x1, f)
    return P, L
MOSS = ("#4a6b28", "#587d30", "#3c5c26", "#6b8a3c")
def mossy(P, x, s, r, cut=None, L=99, x0=-99, x1=99, f=1):
    """Подушка мха на скате."""
    if lod(): return
    n = 9; k = [U(.6, 1.1) for _ in range(n)]; q = [(min(x1 - .02, max(x0 + .02, x + r * k[i] * math.cos(6.283 * i / n))), min(L + .04, max(.02, s + r * .62 * k[i] * math.sin(6.283 * i / n)))) for i in range(n)]; G = []
    if cut and any(cut(*a) for a in q): return
    inn = [((a - x) * .62 + x, (b - s) * .62 + s) for a, b in q]
    for i in range(n):
        j = (i + 1) % n; G.append(([P(*q[i], .05), P(*q[j], .05), P(*inn[j], .125), P(*inn[i], .125)], lin(MOSS[mesh.R.randrange(4)]) * U(.8, 1.1))); G.append(([P(*inn[i], .125), P(*inn[j], .125), P(x, s, .15)], lin(MOSS[mesh.R.randrange(4)]) * U(.9, 1.25)))
    colour(G, "leaf")
def thatch(side, x0, x1, zr, h, run, ov, y0=0., tiers=5, T=.30, sag=.08, cut=None, t=1., seg=.24):
    """Соломенный скат: толстые ступени с рваным краем."""
    sl = math.atan2(h, run); L = math.hypot(h, run) + ov / math.cos(sl); cx, cw = (x0 + x1) / 2, (x1 - x0) / 2; ca, sa = math.cos(sl), math.sin(sl); f = 1 if side < 0 else -1
    def P(x, s, o=0.): k = 1 - ((x - cx) / cw)**2; return V(x, y0 + side * (s * ca + o * sa), zr - s * sa + o * ca - sag * k * (1 - .5 * s / L))
    if lod():
        n4 = np.zeros((4, 2)); c = tone("thatch", t); a, b = [P(x0, 0, T), P(x1, 0, T), P(x1, L, T), P(x0, L, T)], [P(x0, L, T), P(x1, L, T), P(x1, L, 0), P(x0, L, 0)]; u = [P(x0, 0, 0), P(x1, 0, 0), P(x1, L, 0), P(x0, L, 0)]; e0, e1 = [P(x0, 0, 0), P(x0, 0, T), P(x0, L, T), P(x0, L, 0)], [P(x1, 0, 0), P(x1, L, 0), P(x1, L, T), P(x1, 0, T)]
        flat([(np.array(q[::-f]), n4, k) for q, k in ((a, c), (b, c * .7), (u[::-1], c * .4), (e0, c * .75), (e1, c * .75))], "matte", False); return P, L
    G = []; n = max(4, round((x1 - x0) / seg)); xs = np.linspace(x0, x1, n + 1)
    for i in range(tiers):
        s0, s1 = L * i / tiers - (.12 if i else 0), L * (i + 1) / tiers + (.10 if i < tiers - 1 else 0); o0, o1 = T - .10 + .012 * i, T + .02 + .012 * i; low = [s1 + U(-.05, .05) for _ in xs]; mid = [s1 + U(.05, .14) for _ in xs[1:]]
        for k in range(n):
            a, b = xs[k], xs[k + 1]
            if cut and cut((a + b) / 2, (s0 + s1) / 2): continue
            X = Tex("thatch", b - a); c = np.ones(3) * t * U(.86, 1.10) * tint(.04); m = (a + b) / 2; sm = (s0 * .45 + s1 * .55); lift = .05
            q = [P(a, s0, o0), P(b, s0, o0), P(b, sm, o1 + lift), P(a, sm, o1 + lift)]; G.append((q, X.at([0, 0, sm - s0, sm - s0], [0, b - a, b - a, 0]), c * .92)); q = [P(a, sm, o1 + lift), P(b, sm, o1 + lift), P(b, low[k + 1], o1 - .03), P(m, mid[k], o1 - .07), P(a, low[k], o1 - .03)]; G.append((q, X.at([sm - s0, sm - s0, low[k + 1] - s0, mid[k] - s0, low[k] - s0], [0, b - a, b - a, (b - a) / 2, 0]), c * 1.06))
            dn = .15 if i < tiers - 1 else T - .02; e = [P(a, low[k], o1 - .03), P(m, mid[k], o1 - .07), P(m, mid[k] - .10, o1 - dn), P(a, low[k] - .10, o1 - dn)]; g = [P(m, mid[k], o1 - .07), P(b, low[k + 1], o1 - .03), P(b, low[k + 1] - .10, o1 - dn), P(m, mid[k] - .10, o1 - dn)]
            for r in (e, g): G.append((r, X.at([0, .0, .2, .2], [0, .1, .1, 0]), c * .52))
    for x, s in ((x0, 1), (x1, -1)):                       # торец ската
        m = 7
        for i in range(m):
            a, b = L * i / m, L * (i + 1) / m; q = [P(x, a, T + .0), P(x, b, T + .0), P(x, b, -.02), P(x, a, -.02)][::s]; X = Tex("thatch", .4); G.append((q, X.at([0, b - a, b - a, 0], [0, 0, .3, .3])[::s], np.ones(3) * t * U(.62, .78)))
    q = [P(x0, 0, -.0), P(x1, 0, -.0), P(x1, L - .1, -.0), P(x0, L - .1, -.0)][::-1]; G.append((q, Tex("thatch", 1).at([0, 2, 2, 0], [0, 0, .5, .5]), np.ones(3) * .42)); flat([(np.array(p)[::-f], np.asarray(u)[::-f], c) for p, u, c in G], "paint", False); return P, L
def ridge_thatch(x0, x1, zr, w=.42, T=.30, y0=0, sag=.08):
    """Гребень: охапки соломы верхом на коньке, прижаты жердями."""
    if lod(): return
    n = round((x1 - x0) / .42); cx, cw = (x0 + x1) / 2, (x1 - x0) / 2
    for i in range(n):
        a = x0 - .04 + (x1 - x0 + .08) * i / n; b = x0 - .04 + (x1 - x0 + .08) * (i + 1) / n + .03; z = zr + T - sag * (1 - (((a + b) / 2 - cx) / cw)**2) + .10; k = np.linspace(-1, 1, 5); G = []; c = np.ones(3) * U(.95, 1.15); X = Tex("thatch", .5); pt = [(y0 + w * q * U(.96, 1.06), z - .42 * abs(q)**1.4 * w / .42) for q in k]
        for (y1, z1), (y2, z2), j in zip(pt, pt[1:], range(4)): G.append((np.array([(a, y1, z1), (b, y1, z1), (b, y2, z2), (a, y2, z2)]), X.at([j * .2, j * .2, j * .2 + .2, j * .2 + .2], [0, b - a, b - a, 0]), c * (1.0 if 0 < j < 3 else .9)))
        G.append((np.array([(a, y, q) for y, q in pt]), X.at(k * .2 + .2, np.zeros(5)), c * .5)); G.append((np.array([(b, y, q) for y, q in pt[::-1]]), X.at(k * .2 + .2, np.zeros(5)), c * .5)); G += [(np.array([(b, pt[j][0], pt[j][1]), (a, pt[j][0], pt[j][1]), (a, pt[j][0] * .98 + y0 * .02, pt[j][1] - .06), (b, pt[j][0] * .98 + y0 * .02, pt[j][1] - .06)][::1 if j == 0 else -1]), X.at([0, .4, .4, 0], [0, 0, .06, .06]), c * .45) for j in (0, 4)]; flat(G, "paint", False)
def barge(P, L, x, s, w=.20, t=1.15, over=.10, lo=0.):
    """Ветровая доска по краю ската."""
    q = [P(x, .0, .0), P(x, L * .5, 0), P(x, L + .02, 0)]
    if lod(): return
    for a, b in zip(q, q[1:]): log(a, b, .07, w, "brown", t, up=(0, 0, 1), c=.012)
def chimney(x, y, z0, z1, s=.72, smoke=None):
    stone_box(x - s / 2, x + s / 2, y - s / 2, y + s / 2, z0, z1, 1.02)
    for a, h, z in ((s + .18, .13, z1), (s + .02, .10, z1 + .12)):
        with outline(.012): cbox((a, a, h), (x, y, z + h / 2), "mason", 1.12, c=.025)
    if not lod(): colour([([(x - .2, y - .2, z1 + .225), (x + .2, y - .2, z1 + .225), (x + .2, y + .2, z1 + .225), (x - .2, y + .2, z1 + .225)], np.array([.012, .01, .01]))])
def steps(x, y, n, w, top, run=.30, stone=True):
    """Каменное крыльцо перед дверью: ступени уходят к -y."""
    for i in range(n):
        h = top * (n - i) / (n + 0.) - 0; q = w - .10 * (n - 1 - i) * 0 + .16 * i; c = (x, y - run * (i + .5), h / 2 - .1)
        if lod(): cbox((q, run, h + .2), c, "mason", 1.); continue
        m = max(2, round(q / .55)); e = np.linspace(-q / 2, q / 2, m + 1); e[1:-1] += [U(-.08, .08) for _ in range(m - 1)]
        with outline(.010):
            for a, b in zip(e, e[1:]): cbox((b - a - .015, run + .02, h + .2), (x + (a + b) / 2, c[1], c[2]), "mason", U(1.05, 1.25), c=.03)
    solid((x, y - run * n / 2, top / 2 - .1), (w, run * n, top)) if False else [solid((x, y - run * (i + .5), top * (n - i) / n / 2), (w + .16 * i, run, top * (n - i) / n)) for i in range(n)]
