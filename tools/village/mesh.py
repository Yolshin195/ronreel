"""Конструктор деталей дальней деревни (из рецепта паровой повозки): доски, полосы с заклёпками, точёное, трубы, контур тушью.
Оси рецепта: x вперёд, y влево, z вверх, метры. Наружу (glb, Bevy): (x, z, -y)."""
import json, math, struct, random
import numpy as np
from paint_rows import ROWS, PPM, GAIN, S
R = random.Random(4); LOD = False
INK = (.20, .145, .12); V = lambda *a: np.array(a, float)
nrm = lambda a: a / (np.linalg.norm(a, axis=-1, keepdims=True) + 1e-12)
AVG = {}                                                  # средний цвет полосы листа, для вида издали
class Node:
    def __init__(s, name, at=(0, 0, 0), parent=None): s.name, s.at, s.parent, s.buf = name, V(*at), parent, []
NODES = {}; CUR = None; OUT = []                          # OUT — стек контуров (толщина)
def node(name, at=(0, 0, 0), parent=None):
    global CUR
    if name not in NODES: NODES[name] = Node(name, at, parent)
    CUR = NODES[name]; return CUR
class outline:
    """Всё внутри получает тёмный контур: чуть раздутая копия, вывернутая наизнанку."""
    def __init__(s, w=.011): s.w = w
    def __enter__(s): OUT.append(s.w)
    def __exit__(s, *a): OUT.pop()
def add(P, N, UV, C, F, mat="paint", hull=True):
    P = np.asarray(P, float); F = np.asarray(F, int).reshape(-1, 3)
    if not len(F): return
    C = np.broadcast_to(np.asarray(C, float), (len(P), 3)).copy(); CUR.buf.append((mat, P, np.asarray(N, float), np.asarray(UV, float), C, F))
    if OUT and hull and not LOD and mat != "ink":
        q, inv = np.unique(np.round(P, 4), axis=0, return_inverse=True); f = inv.reshape(-1)[F]; f = f[(f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])]
        a, b, c = q[f[:, 0]], q[f[:, 1]], q[f[:, 2]]; g = nrm(np.cross(b - a, c - a)); n = np.zeros_like(q); L = [nrm(b - a), nrm(c - b), nrm(a - c)]
        for k in range(3): w = np.arccos(np.clip((L[k] * -L[k - 1]).sum(1), -1, 1)); np.add.at(n, f[:, k], g * w[:, None])
        n = nrm(n); CUR.buf.append(("ink", q + n * OUT[-1], -n, np.zeros((len(q), 2)), np.tile([.030, .017, .012], (len(q), 1)), f[:, ::-1]))
class Tex:
    """Кусок листа: at(вдоль волокна, поперёк) в метрах -> uv."""
    def __init__(s, row, wide=0.):
        s.row = row; y, h = ROWS[row]; pad = 5; s.k = min(1, (h - 2 * pad) / max(wide * PPM, 1)); s.u0 = R.random(); s.y0 = y + pad + R.random() * max(0, h - 2 * pad - wide * PPM * s.k); s.lo, s.hi = y + pad, y + h - pad
    def at(s, a, b): return np.stack([s.u0 + np.asarray(a) * PPM * s.k / S, np.clip(s.y0 + np.asarray(b) * PPM * s.k, s.lo, s.hi) / S], -1)
def end_uv(p, half):                                      # торец: один из нарисованных спилов
    k = R.randrange(21); y = ROWS["end"][0]; q = np.clip(p / max(half) * .5, -.5, .5) * 84; return np.stack([(k * 96 + 48 + q[:, 0]) / S, (y + 48 + q[:, 1]) / S], -1)
def tone(row, t):
    t = np.ones(3) * np.asarray(t, float); return t * (AVG[row] if LOD else 1)
M_ = "paint"
def matof(row): return "matte" if LOD else ("paint_metal" if row in ("iron", "steel", "copper", "brass") else "paint")
def frame(o, u, v):
    u, v = nrm(V(*u)), nrm(V(*v)); w = np.cross(u, v); m = np.eye(4); m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = u, v, w, o; return m
def ap(M, p): p = np.asarray(p, float); return p @ M[:3, :3].T + M[:3, 3]
def flat(polys, mat, hull=True):
    """polys: [(точки Nx3, uv, цвет)] — каждая грань со своими вершинами и нормалью."""
    P, N, T, C, F = [], [], [], [], []; k = 0
    for p, t, c in polys:
        p = np.asarray(p, float); n = np.zeros(3)
        for i in range(1, len(p) - 1): n = n + np.cross(p[i] - p[0], p[i + 1] - p[0])
        if np.linalg.norm(n) < 1e-9: continue
        P.append(p); N.append(np.tile(nrm(n), (len(p), 1))); T.append(t); C.append(np.broadcast_to(np.asarray(c, float), (len(p), 3))); F += [(k, k + i, k + i + 1) for i in range(1, len(p) - 1)]; k += len(p)
    if P: add(np.vstack(P), np.vstack(N), np.vstack(T), np.vstack(C), F, mat, hull)
def clip(poly, axis, lo, hi):
    for sgn, lim in ((1, lo), (-1, -hi)):
        out = []
        for i in range(len(poly)):
            a, b = poly[i - 1], poly[i]; da, db = sgn * a[axis] - lim, sgn * b[axis] - lim
            if (da >= 0) != (db >= 0): t = da / (da - db); out.append(tuple(np.array(a) * (1 - t) + np.array(b) * t))
            if db >= 0: out.append(tuple(b))
        poly = out
        if not poly: break
    return poly
def inset(poly, c):
    p = np.asarray(poly, float); n = len(p); o = []
    for i in range(n):
        a, b, d = p[i - 1], p[i], p[(i + 1) % n]; e, f = nrm(b - a), nrm(d - b); m = V(-e[1] - f[1], e[0] + f[0]); m = m / max(np.linalg.norm(m), 1e-6); o.append(b + m * c / max(.35, m @ V(-e[1], e[0])))
    return np.array(o)
def prism(poly, T, M, row="oak", t=1., c=.006, edge="ink", grain=0, back=False, hull=True, seg=.45, curve=False, w0=0.):
    """Доска любой формы: контур против часовой в осях (u, v) рамки M, толщина T наружу по w."""
    p = np.asarray(poly, float)
    if LOD: c = 0; seg = 9; hull = False
    d = p.max(0) - p.min(0); X = Tex(row, d[1 - grain]); lo = p.min(0); uv = lambda q: X.at(np.asarray(q)[:, grain] - lo[grain], np.asarray(q)[:, 1 - grain] - lo[1 - grain]); t = tone(row, t); ink = np.array(INK) if edge == "ink" else t * edge
    q = inset(p, c) if c else p; up = lambda a, w: ap(M, np.c_[np.asarray(a), np.full(len(a), w0 + w)]); G = []
    if curve:
        from mathutils.geometry import tessellate_polygon; from mathutils import Vector
        def face(a, w, flip):
            for tri in tessellate_polygon([[Vector((*x, 0)) for x in a]]):
                tri = [a[i] for i in tri]; s = np.cross(np.subtract(tri[1], tri[0]), np.subtract(tri[2], tri[0])); tri = tri if (s > 0) != flip else tri[::-1]; G.append((up(tri, w), uv(tri), t))
        face(q, T, False); back and face(q, 0, True)
    else:
        L = d[grain]; n = max(1, int(L / seg + .5))
        for i in range(n):
            a = clip([tuple(x) for x in q], grain, lo[grain] + L * i / n - (i == 0), lo[grain] + L * (i + 1) / n + (i == n - 1))
            if len(a) > 2: G.append((up(a, T), uv(a), t)); back and G.append((up(a[::-1], 0), uv(a[::-1]), t * .9))
    n = len(p)
    for i in range(n):
        j = (i + 1) % n
        if c: G.append((np.vstack([up(p[[i, j]], T - c), up(q[[j, i]], T)]), uv(np.vstack([p[[i, j]], q[[j, i]]])), ink))
        lw = np.linalg.norm(p[j] - p[i]); G.append((np.vstack([up(p[[i, j]], 0), up(p[[j, i]], T - c)]), X.at([0, lw, lw, 0], [0, 0, T, T]), t * .82))
    flat(G, matof(row), hull)
def rect(a, b, c, d): return [(a, c), (b, c), (b, d), (a, d)]
def cbox(size, at, row="oak", t=1., c=.008, edge=1.28, rot=None, hull=True, seg=.6, taper=None):
    """Брус со снятыми кромками, волокно вдоль длинной стороны, на торцах спил. taper: (масштаб x, y) у +z."""
    s = np.array(size, float) / 2; A = np.eye(3) if rot is None else rot; at = V(*at); g = int(np.argmax(s)); t = tone(row, t); c = 0 if LOD else min(c, s.min() * .6); G = []
    if LOD and np.sort(s)[1] < .035: return
    def pt(q):
        q = np.asarray(q, float).copy()
        if taper is not None: k = (q[:, 2] / s[2] + 1) / 2; q[:, 0] *= 1 + (taper[0] - 1) * k; q[:, 1] *= 1 + (taper[1] - 1) * k
        return q @ A.T + at
    ed = np.array(INK) if edge == "ink" else np.minimum(t * edge, 1.34)
    for ax in range(3):
        u, v = (ax + 1) % 3, (ax + 2) % 3
        if g == v: u, v = v, u
        X = Tex(row, 2 * s[v])
        for sg in (-1, 1):
            n = max(1, round(2 * s[u] / seg)) if (u == g and not LOD) else 1; e = np.linspace(-s[u] + c, s[u] - c, n + 1)
            for a, b in zip(e, e[1:]):
                q = np.zeros((4, 3)); q[:, ax] = sg * s[ax]; q[:, u] = (a, b, b, a); q[:, v] = (-s[v] + c, -s[v] + c, s[v] - c, s[v] - c)
                wood = row in ("oak", "brown", "roof") and ax == g and s[u] < .09 and s[v] < .16 and not LOD; T = end_uv(q[:, [u, v]], (s[u], s[v])) if wood else X.at(q[:, u] + s[u], q[:, v] + s[v])
                r_ = np.linalg.det(np.eye(3)[[ax, u, v]]) * sg; o = slice(None) if r_ > 0 else slice(None, None, -1); G.append((pt(q)[o], T[o], t))
    if c:
        X = Tex(row, c * 2)
        for ax in range(3):
            u, v = (ax + 1) % 3, (ax + 2) % 3
            for a in (-1, 1):
                for b in (-1, 1):
                    q = np.zeros((4, 3)); L = s[ax] - c; q[:, ax] = (-L, L, L, -L); q[:, u] = (a * s[u], a * s[u], a * (s[u] - c), a * (s[u] - c)); q[:, v] = (b * (s[v] - c), b * (s[v] - c), b * s[v], b * s[v])
                    n = np.cross(q[1] - q[0], q[2] - q[0]); f = 1 if n[u] * a + n[v] * b > 0 else -1; G.append((pt(q)[::f], X.at(q[:, ax] + L, [0, 0, c, c])[::f], ed))
        for a in (-1, 1):
            for b in (-1, 1):
                for d in (-1, 1):
                    q = V(a, b, d) * s; q = np.array([q - V(0, b, d) * c, q - V(a, 0, d) * c, q - V(a, b, 0) * c]); f = 1 if a * b * d > 0 else -1; G.append((pt(q)[::f], X.at([0, 0, c], [0, c, 0])[::f], ed))
    flat(G, matof(row), hull)
def rotx(a): c, s = math.cos(math.radians(a)), math.sin(math.radians(a)); return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])
def roty(a): c, s = math.cos(math.radians(a)), math.sin(math.radians(a)); return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
def rotz(a): c, s = math.cos(math.radians(a)), math.sin(math.radians(a)); return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
def beam(a, b, w, h, row="oak", t=1., up=(0, 0, 1), **k):
    """Брус от точки до точки: ширина w, высота h (к up)."""
    a, b = V(*a), V(*b); d = nrm(b - a); s = nrm(np.cross(V(*up), d)); u = np.cross(d, s); cbox((np.linalg.norm(b - a), w, h), (a + b) / 2, row, t, rot=np.stack([d, s, u], 1), **k)
SUN = nrm(V(.42, .62, .66))                              # откуда нарисован блик на железе
RIM = nrm(V(.75, -.60, 0))                                # второй, слабый блик с другой стороны
def shine(n, k=1.):
    d = n @ SUN; h = np.clip((d - .80) / .16, 0, 1); lo = np.clip((-d - .05) / .8, 0, 1); g = np.clip(1 - np.abs(n @ RIM - .72) / .20, 0, 1) * (np.abs(n[..., 2]) < .5); return (1 + k * (.42 * h * h * (3 - 2 * h) + .16 * g - .26 * lo))[..., None]
def rivet(p, n, r=.017, row="iron", t=1.12):
    if LOD: return
    p, n = V(*p), nrm(V(*n)); a = nrm(np.cross(n, V(.3, .5, .81))); b = np.cross(n, a); k = np.arange(6) * math.pi / 3; ring = lambda q, h: p + n * h + (np.cos(k)[:, None] * a + np.sin(k)[:, None] * b) * q
    A, B, C = ring(r * 1.45, .0022), ring(r, r * .22), ring(r * .66, r * .72); X = Tex(row, .05); uv = X.at(np.zeros(4) + [0, .02, .02, 0], [0, 0, .02, .02]); G = []
    for i in range(6): j = (i + 1) % 6; G += [(np.array([A[i], A[j], B[j], B[i]]), uv, INK), (np.array([B[i], B[j], C[j], C[i]]), uv, np.ones(3) * t * .92)]
    G.append((C, X.at(np.cos(k) * .01 + .01, np.sin(k) * .01 + .01), np.ones(3) * t * 1.12)); flat(G, matof(row), False)
def strap(P, N, w, t=.012, row="iron", tint=1., riv=.22, rr=.015, rows=1, skirt=.010, off=0., hull=False):
    """Железная полоса по точкам P с нормалями N: тёмная кайма, светлая кромка, заклёпки."""
    P, N = np.asarray(P, float), nrm(np.asarray(N, float)); n = len(P); D = nrm(np.gradient(P, axis=0)); W = nrm(np.cross(N, D)); L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; X = Tex(row, w); T = tone(row, tint); c = .0045; G = []
    sec = [(-w / 2 - skirt, .0025, INK), (-w / 2, .0025, T * .55), (-w / 2, t - c, np.minimum(T * 1.34, 1.34)), (-w / 2 + c, t, T), (w / 2 - c, t, np.minimum(T * 1.2, 1.34)), (w / 2, t - c, T * .55), (w / 2, .0025, INK), (w / 2 + skirt, .0025, None)]
    if LOD: sec = [(-w / 2, t, T), (w / 2, t, None)]
    for (a, ha, col), (b, hb, _) in zip(sec, sec[1:]):
        for i in range(n - 1):
            q = np.array([P[i] + W[i] * a + N[i] * ha, P[i + 1] + W[i + 1] * a + N[i + 1] * ha, P[i + 1] + W[i + 1] * b + N[i + 1] * hb, P[i] + W[i] * b + N[i] * hb]); uv = X.at([L[i], L[i + 1], L[i + 1], L[i]], np.array([a, a, b, b]) + w / 2); G.append((q, uv, col))
    if not LOD:                                           # торцы
        for i, s in ((0, 1), (n - 1, -1)): q = np.array([P[i] + W[i] * a + N[i] * h for a, h in ((-w / 2, 0), (w / 2, 0), (w / 2, t), (-w / 2, t))]); G.append((q[::s], X.at([0, .02, .02, 0], [0, 0, .01, .01]), T * .6))
    flat(G, matof(row), hull)
    if riv and not LOD:
        m = max(1, int((L[-1] - .06) / riv + .5)); S_ = [L[-1] / 2] if m == 1 and L[-1] < riv else np.linspace(.05, L[-1] - .05, m + 1)
        for s_ in S_:
            p = np.array([np.interp(s_, L, P[:, k]) for k in range(3)]); nn = nrm(np.array([np.interp(s_, L, N[:, k]) for k in range(3)])); i = min(int(np.searchsorted(L, s_)), n - 1)
            for o in ([0] if rows == 1 else [-w * .3, w * .3]): rivet(p + nn * t + W[i] * o, nn, rr, row if row != "steel" else "iron")
def line(a, b, n=2): return np.linspace(V(*a), V(*b), n)
def sweep(P, B, w, h, row="iron", t=1., c=.007, hull=True):
    """Толстая полоса прямоугольного сечения вдоль линии: w — вдоль B, h — поперёк линии."""
    P = np.asarray(P, float); B = nrm(V(*B)); D = nrm(np.gradient(P, axis=0)); N = nrm(np.cross(D, B)); L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; X = Tex(row, .2); T = tone(row, t); a, b = w / 2, h / 2; G = []; c = 0 if LOD else c
    sec = [(-a + c, -b), (a - c, -b), (a, -b + c), (a, b - c), (a - c, b), (-a + c, b), (-a, b - c), (-a, -b + c)] if c else [(-a, -b), (a, -b), (a, b), (-a, b)]; m = len(sec); pt = lambda i, s: P[i] + B * s[0] + N[i] * s[1]
    for k in range(m):
        s, e = sec[k], sec[(k + 1) % m]; col = np.minimum(T * 1.3, 1.34) if c and k % 2 else T; ln = math.dist(s, e)
        for i in range(len(P) - 1): G.append((np.array([pt(i, s), pt(i + 1, s), pt(i + 1, e), pt(i, e)])[::-1], X.at([L[i], L[i + 1], L[i + 1], L[i]], [0, 0, ln, ln])[::-1], col))
    for i, f in ((0, 1), (len(P) - 1, -1)): G.append((np.array([pt(i, s) for s in sec])[::f][::-1], X.at([s[0] + a for s in sec], [s[1] + b for s in sec])[::f][::-1], T * .85))
    # направить наружу
    q, _, _ = G[0]; n = np.cross(q[1] - q[0], q[2] - q[0]); mid = (P[0] + P[1]) / 2
    if n @ (q.mean(0) - mid) < 0: G = [(p[::-1], u[::-1], k) for p, u, k in G]
    flat(G, matof(row), hull)
def lathe(prof, M, n=24, row="iron", t=1., glint=1., smooth=False, hull=True, cap=True, a0=0., mat=None):
    """Точёная деталь вокруг оси w рамки M. prof: [(радиус, высота, полоса листа?, тон?)] снизу вверх."""
    if LOD: n = max(8, n // 3); hull = False
    k = np.arange(n + 1) * 2 * math.pi / n + a0; cs, sn = np.cos(k), np.sin(k); pr = [(p + (None, None))[:4] if len(p) == 2 else (p + (None,))[:4] for p in prof]; z = 0; slopes = []
    for a, b in zip(pr, pr[1:]): d = nrm(V(b[1] - a[1], -(b[0] - a[0]))); slopes.append(d)
    for i, (a, b) in enumerate(zip(pr, pr[1:])):
        rw = a[2] or row; tt = tone(rw, a[3] if a[3] is not None else t); ln = math.dist(a[:2], b[:2])
        if ln < 1e-6: continue
        na = nrm(slopes[i] + slopes[i - 1]) if smooth and i > 0 and slopes[i] @ slopes[i - 1] > .5 else slopes[i]; nb = nrm(slopes[i] + slopes[i + 1]) if smooth and i + 1 < len(slopes) and slopes[i] @ slopes[i + 1] > .5 else slopes[i]
        X = Tex(rw, ln); P, N, T, F = [], [], [], []; rm = max(a[0], b[0])
        for r_, h_, nn, y in ((a[0], a[1], na, 0), (b[0], b[1], nb, ln)): P.append(np.c_[cs * r_, sn * r_, np.full(n + 1, h_)]); N.append(np.c_[cs * nn[0], sn * nn[0], np.full(n + 1, nn[1])]); T.append(X.at(k * rm, np.full(n + 1, y)))
        for j in range(n): F += [(j, j + 1, n + 2 + j), (j, n + 2 + j, n + 1 + j)]
        P, N = np.vstack(P), np.vstack(N) @ M[:3, :3].T; add(ap(M, P), N, np.vstack(T), tt * (shine(N, glint) if glint else 1), F, mat or matof(rw), hull)
    if cap:
        for (r_, h_, rw, _), s in ((pr[0], -1), (pr[-1], 1)):
            if r_ < 1e-4: continue
            rw = rw or row; X = Tex(rw, 2 * r_); P = np.c_[cs[:-1] * r_, sn[:-1] * r_, np.full(n, h_)]; G = ap(M, P); flat([(G[::s], X.at(P[:, 0] + r_, P[:, 1] + r_)[::s], tone(rw, t) * (.95 if s > 0 else .6))], mat or matof(rw), hull)
def tube(P, r, row="brass", n=10, t=1., glint=1.2, hull=True, cap=True):
    P = np.asarray(P, float); m = len(P)
    if LOD: n = 5; hull = False
    if LOD and (r if np.isscalar(r) else max(r)) < .025: return
    D = nrm(np.gradient(P, axis=0)); u = nrm(np.cross(D[0], V(.31, .22, .93))); rr = np.broadcast_to(np.asarray(r, float), (m,)); L = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; X = Tex(row, .1); k = np.arange(n + 1) * 2 * math.pi / n; Q, N, T, F = [], [], [], []
    for i in range(m):
        u = nrm(u - D[i] * (u @ D[i])); w = np.cross(D[i], u); d = np.cos(k)[:, None] * u + np.sin(k)[:, None] * w; Q.append(P[i] + d * rr[i]); N.append(d); T.append(X.at(np.full(n + 1, L[i]), k * rr[i]))
    for i in range(m - 1):
        for j in range(n): a = i * (n + 1) + j; F += [(a, a + 1, a + n + 2), (a, a + n + 2, a + n + 1)]
    N = np.vstack(N); add(np.vstack(Q), N, np.vstack(T), tone(row, t) * shine(N, glint), F, matof(row), hull)
    if cap: flat([(Q[0][:-1][::-1], X.at(np.zeros(n), np.linspace(0, .05, n)), tone(row, t) * .8), (Q[-1][:-1], X.at(np.zeros(n), np.linspace(0, .05, n)), tone(row, t))], matof(row), hull)
def pipe(P, r, row="brass", bend=.09, n=10, collars=True, flange=(True, True), t=1.):
    """Труба с плавными коленами, муфтами у колен и фланцами на концах."""
    P = [V(*p) for p in P]; Q = [P[0]]; J = []
    for a, b, c in zip(P, P[1:], P[2:]):
        d, e = nrm(a - b), nrm(c - b); q = min(bend, np.linalg.norm(a - b) * .48, np.linalg.norm(c - b) * .48); s, f = b + d * q, b + e * q; J += [(s, -d), (f, e)]
        for k in np.linspace(0, 1, 2 if LOD else 6): Q.append((1 - k)**2 * s + 2 * k * (1 - k) * b + k * k * f)
    Q.append(P[-1]); tube(Q, r, row, n, t); fr = lambda p, d: frame(p, np.cross(d, V(.3, .8, .52)), np.cross(d, np.cross(d, V(.3, .8, .52))))
    if LOD: return
    if collars:
        for p, d in J: h = r * .42; lathe([(r * 1.0, -h), (r * 1.28, -h * .8), (r * 1.28, h * .8), (r * 1.0, h)], fr(p, d), n + 2, row, t * 1.08, cap=False)
    for on, p, d in ((flange[0], P[0], nrm(P[1] - P[0])), (flange[1], P[-1], nrm(P[-2] - P[-1]))):
        if on:
            M = fr(p, d); lathe([(r * 1.95, 0), (r * 1.95, .018), (r * 1.55, .026), (r * 1.4, .05), (r, .056)], M, n + 4, row, t, cap=False)
            for k in range(5): a = k * 2 * math.pi / 5; rivet(ap(M, [[math.cos(a) * r * 1.72, math.sin(a) * r * 1.72, .020]])[0], M[:3, 2], r * .22, row)
def ball(at, rad, row, t=1., sub=2, squash=(1, 1, 1), jit=0., flatten=False, hull=True, power=2., rot=None):
    """Комок: шар или подушка (power > 2 — квадратнее)."""
    P = [V(*p) for p in ((-1, PHI, 0), (1, PHI, 0), (-1, -PHI, 0), (1, -PHI, 0), (0, -1, PHI), (0, 1, PHI), (0, -1, -PHI), (0, 1, -PHI), (PHI, 0, -1), (PHI, 0, 1), (-PHI, 0, -1), (-PHI, 0, 1))]; F = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
    if LOD: sub = min(sub, 1)
    for _ in range(sub):
        C, G = {}, []
        def mid(a, b):
            k = (min(a, b), max(a, b))
            if k not in C: C[k] = len(P); P.append((P[a] + P[b]) / 2)
            return C[k]
        for a, b, c in F: x, y, z = mid(a, b), mid(b, c), mid(c, a); G += [(a, x, z), (b, y, x), (c, z, y), (x, y, z)]
        F = G
    p = nrm(np.array(P)); p = p / (np.abs(p)**power).sum(1, keepdims=True)**(1 / power); p = p * (1 + jit * np.array([R.uniform(-1, 1) for _ in P]))[:, None] * np.array(squash) * rad
    if rot is not None: p = p @ rot.T
    p = p + V(*at); F = np.array(F); X = Tex(row, .2)
    if flatten: flat([(p[f], X.at(p[f][:, 0] * .7, p[f][:, 2] * .3 + .05), tone(row, t) * R.uniform(.75, 1.3)) for f in F], matof(row), hull); return
    n = np.zeros_like(p); g = np.cross(p[F[:, 1]] - p[F[:, 0]], p[F[:, 2]] - p[F[:, 0]]); [np.add.at(n, F[:, k], g) for k in range(3)]; add(p, nrm(n), X.at(p[:, 0], p[:, 1] * .5 + p[:, 2] * .5 - p[:, 2].min() * .5 + .02), tone(row, t), F, matof(row), hull)
PHI = (1 + 5**.5) / 2
def grid(f, nu, nv, row, t=1., scale=(1, 1), col=None, both=False, mat=None, hull=True):
    """Гладкая поверхность f(u, v), u и v от 0 до 1."""
    if LOD: nu, nv = min(nu, 2), min(nv, 2)
    U, W = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1), indexing="ij"); P = np.array([[f(u, v) for v in np.linspace(0, 1, nv + 1)] for u in np.linspace(0, 1, nu + 1)], float); du, dv = np.gradient(P, axis=0), np.gradient(P, axis=1); N = nrm(np.cross(du, dv)).reshape(-1, 3); X = Tex(row, scale[1]); C = tone(row, t) * (np.ones(U.size)[:, None] if col is None else np.array([col(u, v) for u, v in zip(U.ravel(), W.ravel())]).reshape(U.size, -1)); F = []
    for i in range(nu):
        for j in range(nv): a = i * (nv + 1) + j; F += [(a, a + nv + 1, a + nv + 2), (a, a + nv + 2, a + 1)]
    F = np.array(F); T = X.at(U.ravel() * scale[0], W.ravel() * scale[1]); m = mat or matof(row); add(P.reshape(-1, 3), N, T, C, F, m, hull)
    if both: add(P.reshape(-1, 3), -N, T, C, F[:, ::-1], m, False)

# ---------------------------------------------------------------- мягкие тени в цвет вершин и файл
def shade(dist=.55, rays=26, power=.78, ground=True):
    from mathutils.bvhtree import BVHTree; from mathutils import Vector
    def base(n): p = np.zeros(3); m = n; 
    off = {}
    for n in NODES.values():
        a, m = n.at.copy(), n
        while m.parent: m = NODES[m.parent]; a = a + m.at
        off[n.name] = a
    P, F, k = [], [], 0
    for n in NODES.values():
        for mat, p, *_, f in n.buf:
            if mat in ("ink", "glow", "fire", "leaf"): continue
            P.append(p + 0); F.append(f + k); k += len(p)
    if not P: return
    P = np.vstack(P); F = np.vstack(F); T = BVHTree.FromPolygons(P.tolist(), F.tolist()); D = []
    for i in range(rays): z = math.sqrt((i + .5) / rays); a = i * 2.39996; q = math.sqrt(1 - z * z); D.append((q * math.cos(a), q * math.sin(a), z))
    D = np.array(D); mem = {}
    for n in NODES.values():
        for mat, p, N, _, C, _f in n.buf:
            if mat not in ("paint", "paint_metal", "matte"): continue
            for i in range(len(p)):
                key = (*np.round(p[i], 3), *np.round(N[i], 1))
                if key not in mem:
                    w = N[i]; u = nrm(np.cross(w, V(.31, .22, .93) if abs(w[2]) < .9 else V(1, .1, 0))); d = D @ np.stack([u, np.cross(w, u), w]); o = p[i] + w * .012; occ = 0.
                    for q in d:
                        h = T.ray_cast(o + q * .004, q, dist)[3]
                        if h is None and ground and q[2] < -1e-3 and o[2] / -q[2] < dist: h = o[2] / -q[2]
                        if h is not None: occ += 1 - h / dist
                    mem[key] = occ / rays
                k = min(1, mem[key] * power * 1.3); C[i] *= (1 - k) + k * .42 * np.array([1.0, .93, .95])
                if ground: C[i] *= .80 + .20 * min(1, max(0, p[i][2]) / 1.0)
KINDS = dict(matte=0, stone=1, glow=2, leaf=6, fire=9)     # вид поверхности в альфе цвета, как у остальной долины
def write(path, tex, nodes, extra=()):
    """glb: узлы, материалы, лист рядом (tex — имя файла). Всё без листа собрано в один материал долины matte."""
    names = ["paint", "paint_metal", "ink", "matte"]
    MATS = dict(paint=dict(pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicFactor=0, roughnessFactor=.86)), paint_metal=dict(pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicFactor=.25, roughnessFactor=.48)),
        ink=dict(pbrMetallicRoughness=dict(metallicFactor=0, roughnessFactor=1), extensions=dict(KHR_materials_unlit={})), matte=dict(pbrMetallicRoughness=dict(metallicFactor=0, roughnessFactor=.9), doubleSided=True))
    b = bytearray(); V_, A, ME, NO = [], [], [], []; used = []; stat = {}
    def put(a, target, typ, comp, norm=False, mm=False):
        while len(b) % 4: b.append(0)
        V_.append(dict(buffer=0, byteOffset=len(b), byteLength=a.nbytes, target=target)); b.extend(a.tobytes()); d = dict(bufferView=len(V_) - 1, componentType=comp, count=len(a) if a.ndim > 1 else a.size, type=typ)
        if norm: d["normalized"] = True
        if mm: d["min"], d["max"] = a.min(0).tolist(), a.max(0).tolist()
        A.append(d); return len(A) - 1
    sw = lambda p: np.stack([p[:, 0], p[:, 2], -p[:, 1]], 1).astype("<f4"); idx = {}; kids = {}
    for n in nodes:
        q = dict(name=n.name, translation=[round(float(x), 5) for x in (n.at[0], n.at[2], -n.at[1])]); by = {}
        for e in n.buf: by.setdefault("matte" if e[0] in KINDS else e[0], []).append(e)
        pr = []; stat[n.name] = 0
        for mat, L in by.items():
            if mat not in used: used.append(mat)
            k = 0; I = []
            for e in L: I.append(e[5] + k); k += len(e[1])
            P = np.vstack([e[1] for e in L]) - n.at; c = np.vstack([np.c_[np.clip(e[4] / (GAIN if mat.startswith("paint") else 1), 0, 1) * (.7 if e[0] == "fire" else 1), np.full(len(e[4]), 1 - KINDS.get(e[0], 0) / 16)] for e in L]); stat[n.name] += sum(len(e[5]) for e in L); N_ = nrm(np.vstack([e[2] for e in L])); T_ = np.vstack([e[3] for e in L]); I = np.vstack(I)
            rec = np.c_[np.round(P, 4), np.round(N_, 3), np.round(c, 4)] if not mat.startswith("paint") else np.c_[np.round(P, 4), np.round(N_, 3), np.round(c, 4), np.round(T_, 5)]; _, first, inv = np.unique(rec, axis=0, return_index=True, return_inverse=True); I = inv.reshape(-1)[I]; P, N_, c, T_ = P[first], N_[first], c[first], T_[first]
            at = dict(POSITION=put(sw(P), 34962, "VEC3", 5126, mm=True), NORMAL=put(sw(N_), 34962, "VEC3", 5126), COLOR_0=put((c * 65535 + .5).astype("<u2"), 34962, "VEC4", 5123, True))
            if mat.startswith("paint"): at["TEXCOORD_0"] = put(T_.astype("<f4"), 34962, "VEC2", 5126)
            pr.append(dict(attributes=at, indices=put(I.astype("<u4").ravel(), 34963, "SCALAR", 5125), material=mat))
        if pr: ME.append(dict(name=n.name, primitives=pr)); q["mesh"] = len(ME) - 1
        idx[n.name] = len(NO); NO.append(q)
        if n.parent: kids.setdefault(n.parent, []).append(idx[n.name])
    for name, p in extra: NO.append(dict(name=name, translation=[float(x) for x in (p[0], p[2], -p[1])]))
    for k, c in kids.items(): NO[idx[k]]["children"] = c
    sub = {i for c in kids.values() for i in c}; used.sort(key=names.index)
    for m in ME:
        for p in m["primitives"]: p["material"] = used.index(p["material"])
    while len(b) % 4: b.append(0)
    j = dict(asset=dict(version="2.0", generator="ronreel tools/village"), scene=0, scenes=[dict(nodes=[i for i in range(len(NO)) if i not in sub])], nodes=NO, meshes=ME, accessors=A, bufferViews=V_, buffers=[dict(byteLength=len(b))], materials=[dict(name=m, **MATS[m]) for m in used], extensionsUsed=["KHR_materials_unlit"])
    if "paint" in used or "paint_metal" in used: j.update(images=[dict(name="sheet", uri=tex)], samplers=[dict(magFilter=9729, minFilter=9987, wrapS=10497, wrapT=33071)], textures=[dict(source=0, sampler=0)])
    js = json.dumps(j, separators=(",", ":")).encode(); js += b" " * (-len(js) % 4)
    open(path, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(b)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(b), b"BIN\0") + b); print("GLB", path.split("/")[-1], round((28 + len(js) + len(b)) / 1e6, 2), "МБ", stat, sum(stat.values())); return stat
