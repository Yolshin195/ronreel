"""Вещи деревни: старые деревья, изгороди, фонари, крытые повозки, тележка, колодец, частокол, грядки, мост, указатель."""
from houses import *
BARK = "brown"
def big_tree(name="tree_a", r=1.35, H=15., seed=3, crown=7.5):
    """Старое дерево со сказочной картинки: корни, перекрученный ствол, мох, широкая крона."""
    node(name); mesh.R.seed(seed); n = 9 if lod() else 22; ph = [U(0, 6.3) for _ in range(4)]; rows = 5 if lod() else 13; T = H * .55
    lean = lambda t: V(.9 * math.sin(t * 2.0 + ph[0]) * t, .7 * math.sin(t * 1.7 + ph[1]) * t, 0)
    def ring(t):
        a = np.arange(n + 1) * 2 * math.pi / n; fl = 1 + 1.15 * math.exp(-t * 9); rad = r * (.62 + .38 * (1 - t)) * fl; k = 1 + (.16 + .34 * math.exp(-t * 7)) * np.sin(a * 5 + ph[2] + t * 2.2) * 1. + .07 * np.sin(a * 11 + ph[3]); return np.c_[np.cos(a) * rad * k, np.sin(a) * rad * k, np.full(n + 1, t * T - .25)] + lean(t)
    R_ = [ring(i / rows) for i in range(rows + 1)]; G = []; X = Tex(BARK, 1.6); L = 2 * math.pi * r
    for i in range(rows):
        for k in range(n): q = np.array([R_[i][k], R_[i][k + 1], R_[i + 1][k + 1], R_[i + 1][k]]); d = np.linalg.norm(q[:2].mean(0)[:2] - lean(i / rows)[:2]) / (r * (.62 + .38 * (1 - i / rows)) * (1 + 1.15 * math.exp(-i / rows * 9))); G.append((q, X.at([i * T / rows, i * T / rows, (i + 1) * T / rows, (i + 1) * T / rows], np.array([k, k + 1, k + 1, k]) / n * 1.6), tone(BARK, .62 + .55 * max(0, d - .6))))
    flat(G, matof(BARK), False)
    if not lod():                                           # контур и мох на северной стороне
        P = np.vstack(R_); F = [f for i in range(rows) for k in range(n) for f in ((i * (n + 1) + k, i * (n + 1) + k + 1, (i + 1) * (n + 1) + k + 1), (i * (n + 1) + k, (i + 1) * (n + 1) + k + 1, (i + 1) * (n + 1) + k))]; F = np.array(F); c = np.array([lean(i / rows) + V(0, 0, i * T / rows) for i in range(rows + 1)]).repeat(n + 1, 0); N = nrm((P - c) * V(1, 1, 0)); mesh.CUR.buf.append(("ink", P + N * .035, -N, np.zeros((len(P), 2)), np.tile([.030, .017, .012], (len(P), 1)), F[:, ::-1]))
        for _ in range(26):
            i = mesh.R.randrange(0, 5); k = mesh.R.randrange(n); q = R_[i][k] * .5 + R_[i + 1][k] * .5; o = nrm((q - lean(i / rows)) * V(1, 1, 0)); s = V(-o[1], o[0], 0); w, h = U(.2, .5), U(.3, .7); p = [q + o * .05 + s * w * math.cos(x) + V(0, 0, h * math.sin(x)) for x in np.arange(6) * 1.047]; colour([(p, lin(MOSS[mesh.R.randrange(4)]) * U(.6, .95))], "leaf")
    # корни
    for k in range(4 if lod() else 8):
        a = k * 2 * math.pi / (4 if lod() else 8) + U(-.3, .3); l = U(1.6, 3.4) * r; w = np.linspace(0, 1, 3 if lod() else 7); b = U(-.5, .5); q = [(math.cos(a + b * t) * (r * .9 + l * t), math.sin(a + b * t) * (r * .9 + l * t), .62 * r * (1 - t)**2.2 - .16 * t + .06 * math.sin(t * 9)) for t in w]
        if lod(): continue
        with outline(.02): tube(q, [.36 * r * (1 - .82 * t) for t in w], BARK, 7, .85, .5, cap=False)
    # ветви и крона
    top = lean(1.) + V(0, 0, T - .3); m = 4 if lod() else 7; C = [(top + V(0, 0, crown * .62), crown * .62)]
    for k in range(m):
        a = k * 2 * math.pi / m + U(-.25, .25); l = crown * U(.62, .95); e = top + V(math.cos(a) * l, math.sin(a) * l, crown * U(.14, .46)); s = lean(.86) + V(0, 0, T * U(.80, .93)); mid = s * .45 + e * .55 + V(0, 0, -crown * .05); C.append((e + V(0, 0, crown * .12), crown * U(.36, .5)))
        if not lod():
            with outline(.02): tube([s, s * .7 + mid * .3 + V(0, 0, .3), mid, e], [r * .42, r * .33, r * .22, r * .08], BARK, 7, .8, .4, cap=False)
    G1, G2, G3 = lin("#3f7a36"), lin("#5c9a40"), lin("#86ad48")
    for i, (p, q) in enumerate(C):
        n0 = len(mesh.CUR.buf); ball(p, q, "leaf", G2, 1 if lod() else 2, (1.12, 1.12, .74), .10, True); e = mesh.CUR.buf[-1]; h = np.clip((e[1][:, 2] - p[2]) / (q * .74), -1, 1)[:, None]; k = e[4] / G2; e[4][:] = np.where(h < 0, G1 * (1 + .45 * h) + (G2 - G1) * (1 + h) * .5, G2 + (G3 - G2) * h) * k
        if not lod():                                       # лохматый край
            for _ in range(46): u = U(0, 6.3); z = U(-.75, .8); v = V(math.cos(u) * math.sqrt(1 - z * z) * 1.12, math.sin(u) * math.sqrt(1 - z * z) * 1.12, z * .74); b = p + v * q * .97; s = nrm(np.cross(v, V(0, 0, 1))); w = U(.35, .75); colour([([b - s * w * .5, b + s * w * .5, b + v * U(.3, .6) + V(0, 0, U(-.35, .1))], (G2 if z > -.1 else G1) * U(.75, 1.3)), ([b - s * w * .3 + V(0, 0, .3), b + s * w * .6 + V(0, 0, .25), b + v * U(.3, .7) + V(0, 0, .5)], (G3 if z > .2 else G2) * U(.75, 1.2))], "leaf")
    solid((0, 0, 3), (r * 1.9, r * 1.9, 6)); solid((0, 0, 3), (r * 1.9, r * 1.9, 6), 45)
def fence():
    """Звено изгороди 3 м: круглые столбики, две жерди."""
    node("fence"); 
    for x in (-1.5, -.5, .5):
        h = 1.05 + U(-.05, .05)
        if lod(): cbox((.14, .14, h), (x, 0, h / 2), "oak", .9); continue
        with outline(.010): lathe([(.075, -.25), (.075, h - .06), (.05, h)], frame((x, 0, 0), (1, 0, 0), (0, 1, 0)), 8, "oak", U(.8, .95), .6)
    for z in (.42, .82):
        if lod(): cbox((3.0, .06, .10), (0, -.06, z), "oak", .9); continue
        for a, b in ((-1.56, -.42), (-.58, 1.56)): log((a, -.09, z + U(-.03, .03)), (b, -.09, z + U(-.03, .03)), .055, .115, "oak", .95)
    solid((0, 0, .5), (3.0, .16, 1.0))
def gate_arch():
    """Ворота деревни: два резных столба, крыша из дранки, фонари, доска с колесом."""
    node("gate_arch"); w = 4.5; h = 5.2
    for s in (-1, 1):
        log((s * w, 0, -.3), (s * w, 0, h), .34, .34, "brown", 1.2, up=(0, 1, 0), c=.04); log((s * w, -.0, h - 1.2), (s * (w - 1.1), 0, h - .12), .18, .2, "brown", 1.2); log((s * w, 0, h - 1.2), (s * (w + .8), 0, h - .12), .16, .18, "brown", 1.2); solid((s * w, 0, h / 2), (.42, .42, h))
        for y in (-1, 1): log((s * w, y * .95, 0), (s * w, y * .1, 1.7), .15, .15, "brown", 1.15); solid((s * w, y * .55, .5), (.2, .8, 1.))
        lod() or stone_box(s * w - .34, s * w + .34, -.34, .34, -.2, .42, 1., cap=1.1)
        if not lod(): log((s * w - s * .1, 0, 3.3), (s * w - s * .95, 0, 3.3), .09, .1); lantern((s * w - s * .85, 0, 2.55), 1.15, .2)
        else: lantern((s * w - s * .85, 0, 2.55), 1.15)
    log((-w - 1.0, 0, h), (w + 1.0, 0, h), .3, .32, "brown", 1.25, c=.03); shingles(-1, -w - 1.3, w + 1.3, h + .95, .62, .8, .12, sag=-.10, moss=2, step=.3); shingles(1, -w - 1.3, w + 1.3, h + .95, .62, .8, .12, sag=-.10, moss=2, step=.3); ridge(-w - 1.3, w + 1.3, h + .95, -.10)
    M = frame((0, -.2, h - .95), (1, 0, 0), (0, 0, 1))        # колесо на цепях
    if lod(): lathe([(.62, 0), (.62, .1)], M, 24, "brown", 1.1); return
    a = np.arange(25) * 2 * math.pi / 24
    with outline(.012): sweep(ap(M, np.c_[.66 * np.cos(a), .66 * np.sin(a), np.full(25, .06)]), M[:3, 2], .11, .13, "brown", 1.2)
    for i in range(8): x = i * math.pi / 4; log(*ap(M, [(.12 * math.cos(x), .12 * math.sin(x), .06), (.62 * math.cos(x), .62 * math.sin(x), .06)]), .06, .06, "oak", 1., up=M[:3, 2])
    lathe([(.17, -.02), (.17, .12), (.10, .17)], M, 12, "iron", 1.); [tube([(s * .45, -.14, h - .5), (s * .45, -.14, h - .12)], .014, "iron", 5) for s in (-1, 1)]
def lantern_post():
    """Столб с фонарём на крюке."""
    node("lantern_post"); log((0, 0, -.3), (0, 0, 2.9), .15, .15, "brown", 1.2, up=(0, 1, 0), c=.02); log((-.12, 0, 2.72), (.78, 0, 2.80), .09, .10, "brown", 1.2); log((0, 0, 2.2), (.5, 0, 2.72), .07, .08, "brown", 1.2); lantern((.66, 0, 2.12), 1.05, .0 if lod() else .16); solid((0, 0, 1.4), (.18, .18, 2.8)); lod() or rock((-.18, .1, 0), .2, .95, moss=True)
def bridge(L=11., w=4.6):
    """Горбатый с виду, ровный под колесом: настил, перила, быки. Ось y — вдоль дороги, верх настила z=0."""
    node("bridge"); n = 1 if lod() else round(L / .27)
    for i in range(n): cbox((w + U(-.1, .14) * (n > 1), L / n - .015, .09), (U(-.04, .04), -L / 2 + L * (i + .5) / n, -.045 + (U(-.006, .006) if n > 1 else 0)), "oak", U(.72, .98), c=.012, hull=False)
    for s in (-1, 1):
        x = s * (w / 2 - .06); log((s * (w / 2 - .5), -L / 2 - .2, -.24), (s * (w / 2 - .5), L / 2 + .2, -.24), .26, .30, "brown", 1.1)
        for k in range(5): y = -L / 2 + .3 + (L - .6) * k / 4; log((x, y, -1.9 if k in (1, 3) else -.4), (x, y, 1.12), .17, .17, "brown", 1.2, up=(0, 1, 0), c=.02); k in (1, 3) and log((x, y, -1.2), (x - s * .9, y, -.3), .11, .13)
        for z in (.55, 1.02): log((x, -L / 2, z), (x, L / 2, z), .09, .13, "brown", 1.25)
        for k in range(4): y = -L / 2 + .3 + (L - .6) * k / 4; lod() or log((x, y + .1, .08), (x, y + (L - .6) / 4 - .1, .5), .06, .08, "oak", .95)
        solid((x, 0, .5), (.18, L, 1.1)); log((x, -L / 2 + .3, 1.1), (x, -L / 2 + .3, 1.95), .12, .12, "brown", 1.2, up=(0, 1, 0)); lantern((x, -L / 2 + .3, 1.95), .95)
    for y in (-L / 2 + .1, L / 2 - .1): stone_box(-w / 2 - .3, w / 2 + .3, y - .55, y + .55, -2.2, -.10, 1.)
def signpost(text=True):
    """Указатель на развилке: доска-стрелка со словом «Деревня» показывает на -x, лицом к -y."""
    node("signpost"); log((0, 0, -.3), (.03, 0, 2.75), .17, .17, "brown", 1.2, up=(0, 1, 0), c=.02); solid((0, 0, 1.3), (.2, .2, 2.6))
    def arrow(z, l, s, h=.36, t=.95):
        P = [(-.25, -h / 2), (l - .28, -h / 2), (l, 0), (l - .28, h / 2), (-.25, h / 2)]; P = P if s > 0 else [(-x, y) for x, y in P[::-1]]
        with outline(.014): prism(P, .07, frame((0, -.14, z), (1, 0, 0), (0, 0, 1)), "oak", t, .012, back=True)
    arrow(2.25, 1.95, -1, .50, 1.08)
    if not lod():
        import bpy, os
        cu = bpy.data.curves.new("t", "FONT"); cu.body = "Деревня"; cu.size = .34; cu.offset = .010; cu.align_x = "CENTER"; cu.align_y = "CENTER"; cu.resolution_u = 2; cu.font = bpy.data.fonts.load(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/fonts/DejaVuSans.ttf")); ob = bpy.data.objects.new("t", cu); me = ob.to_mesh(); me.calc_loop_triangles(); v = np.array([q.co[:] for q in me.vertices]); k = min(1.2, 1.55 / np.ptp(v[:, 0])); colour([(np.array([(-.74 + v[i][0] * k, -.2125, 2.25 + v[i][1] * k) for i in t.vertices]), np.array([.045, .02, .012])) for t in me.loop_triangles])
        lathe([(.12, 0), (.02, .16)], frame((.03, 0, 2.75), (1, 0, 0), (0, 1, 0)), 4, "brown", 1.2, a0=.785)
        rock((-.3, .15, 0), .32, 1., moss=True); rock((.28, .25, -.02), .2, .95); [bloom((U(-.6, .6), U(-.5, .3), U(.2, .3)), .06) for _ in range(8)]; leaves((0, -.2, 0), .6, 30, .28)
    lantern((.42, -.05, 1.75), .95, 0 if lod() else .15); log((.0, -.05, 2.42), (.55, -.05, 2.42), .07, .08)
def wheel_(x, y, z, r, s=1, n=10):
    """Колесо со спицами: ось y."""
    M = frame((x, y - .05, z), (1, 0, 0), (0, 0, 1)); a = np.arange(21) * 2 * math.pi / 20
    if lod(): lathe([(r, 0), (r, .1)], M, 24, "brown", 1.); return
    with outline(.010): sweep(ap(M, np.c_[(r - .05) * np.cos(a), (r - .05) * np.sin(a), np.full(21, .05)]), M[:3, 2], .09, .10, "brown", 1.2, .012)
    lathe([(r + .004, .015), (r + .008, .085)], M, 20, "iron", 1., cap=False, hull=False)
    for i in range(n): t = i * 2 * math.pi / n; log(*ap(M, [(.08 * math.cos(t), .08 * math.sin(t), .05), ((r - .08) * math.cos(t), (r - .08) * math.sin(t), .05)]), .05, .05, "oak", 1., up=M[:3, 2], ink=.007)
    lathe([(.12, -.05), (.12, .13), (.07, .17)], M, 10, "brown", 1.2)
def wagon():
    """Крытая повозка с картинок: холст на дугах, большие колёса сзади. Перёд — +x."""
    node("wagon"); l, w, z = 3.4, 1.5, .95
    for y in (-1, 1):
        for i in range(3): log((-l / 2, y * w / 2, z + .12 + .2 * i), (l / 2, y * w / 2, z + .12 + .2 * i), .045, .185, "oak", U(.8, 1.))
        for x in (-l / 2 + .1, 0, l / 2 - .1): log((x, y * (w / 2 + .04), z - .02), (x, y * (w / 2 + .05), z + .68), .07, .08, "brown", 1.2, up=(1, 0, 0))
        wheel_(-1.05, y * (w / 2 + .20), .62, .62); wheel_(1.15, y * (w / 2 + .20), .50, .50)
    cbox((l, w, .08), (0, 0, z), "brown", 1.); [log((x, -w / 2 - .25, r), (x, w / 2 + .25, r), .12, .12) for x, r in ((-1.05, .62), (1.15, .5))]; [log((s * l / 2, -w / 2, z + .3), (s * l / 2, w / 2, z + .3), .05, .5, "oak", .9) for s in (-1, 1)]
    m = 3 if lod() else 10; k = 3 if lod() else 12; H = 1.35
    def f(u, v): a = math.pi * (v * 1.0); x = -l / 2 - .15 + (l + .3) * u; b = .05 * math.sin(u * math.pi * 4)**2; return (x, -(w / 2 + .06) * math.cos(a) * (1 - .06 * math.sin(a)), z + .55 + (H - b) * math.sin(a)**.8)
    grid(f, m, k, "canvas", .95, (l, 3.), both=True)
    if not lod():
        for u in (.0, .25, .5, .75, 1.): tube([V(*f(u, v)) * 1. - V(0, 0, .02) for v in np.linspace(0, 1, 11)], .022, "brown", 5, 1.2, hull=False)
        for y in (-.35, .35): log((l / 2, y, .62), (l / 2 + 1.9, y * .8, .12), .07, .08)
        sack(-.4, .25, z); sack(-.5, -.3, z, 1.05); crate(-1.2, .1, z, .55, 9); sack(.7, .3, z); sack(.75, -.3, z, .9); bucket(-l / 2 - .22, .3, .45)
    solid((0, 0, 1.1), (l, w + .4, 2.1))
def cart():
    """Тележка с мешками и сеном."""
    node("cart"); l, w, z = 2.2, 1.2, .78; cbox((l, w, .07), (0, 0, z), "brown", 1.)
    for y in (-1, 1):
        for i in range(2): log((-l / 2, y * w / 2, z + .14 + .2 * i), (l / 2, y * w / 2, z + .14 + .2 * i), .045, .17, "oak", U(.8, 1.))
        wheel_(0, y * (w / 2 + .17), .60, .60); log((l / 2 - .2, y * .42, z - .05), (l / 2 + 1.7, y * .36, .10), .08, .09)
    for s in (-1, 1): log((s * l / 2, -w / 2, z + .24), (s * l / 2, w / 2, z + .24), .05, .36, "oak", .9)
    log((0, -w / 2 - .2, .6), (0, w / 2 + .2, .6), .11, .11); solid((0, 0, .8), (l, w + .3, 1.2))
    if lod(): cbox((l * .9, w * .9, .5), (0, 0, z + .3), "canvas", .85); return
    for i, (x, y) in enumerate(((-.7, -.3), (-.65, .32), (-.1, -.28), (-.05, .3), (-.4, 0))): sack(x, y, z + (.03 if i < 4 else .36), .98, U(.85, 1.1))
    crate(.6, .1, z + .03, .62, 5); barrel(.62, -.42 + .1, z + .03, .1) if False else None; log((-.9, 0, z + .75), (.2, 0, z + .75), .02, .02)
def well():
    """Колодец под крышей."""
    node("well"); n = 12; r = .85
    for i in range(2):
        for k in range(n if not lod() else 0):
            a = (k + .5 * i) * 2 * math.pi / n; cbox((.44, .30, .36), (r * math.cos(a), r * math.sin(a), .2 + .37 * i), "mason", U(.95, 1.2), c=.04, rot=rotz(math.degrees(a) + 90))
    if lod(): lathe([(1, 0), (1, .8)], frame((0, 0, 0), (1, 0, 0), (0, 1, 0)), 24, "mason", 1.)
    colour([([(.7 * math.cos(x), .7 * math.sin(x), .55) for x in np.arange(10) * .6283], np.array([.02, .04, .07]))])
    for s in (-1, 1): log((s * .95, 0, 0), (s * .95, 0, 2.35), .15, .15, "brown", 1.2, up=(0, 1, 0))
    tube([(-1.1, 0, 1.55), (1.2, 0, 1.55)], .08, "brown", 8, 1.1); lod() or (tube([(1.2, 0, 1.55), (1.2, .3, 1.55), (1.42, .3, 1.55)], .02, "iron", 5), tube([(.1, 0, 1.5), (.1, 0, 1.15)], .014, "canvas", 5, .8), bucket(.1, 0, .74), [lathe([(.105, -.03), (.105, .03)], frame((x, 0, 1.55), (0, 1, 0), (0, 0, 1)), 8, "canvas", .8) for x in (-.05, .02, .09, .16, .23)])
    for s in (-1, 1): shingles(s, -1.35, 1.35, 3.0, .75, .85, .12, sag=.04, moss=1, step=.3)
    ridge(-1.35, 1.35, 3.0, .04); gable_boards(-1.35, 1.35, 3.0, .75, .85, .10); solid((0, 0, .4), (1.9, 1.9, .85)); [solid((s * .95, 0, 1.2), (.18, .18, 2.4)) for s in (-1, 1)]
def palisade():
    """Дуга частокола на 1/12 круга радиуса 7,5 м: заострённые брёвна. Центр круга — начало координат, дуга вокруг -y."""
    node("palisade"); r = 7.5; n = 14
    for k in range(n if not lod() else 5):
        m = n if not lod() else 5; a = -math.pi / 2 + math.pi / 6 * ((k + .5) / m - .5); h = 1.5 + U(-.12, .12); M = frame((r * math.cos(a), r * math.sin(a), 0), (1, 0, 0), (0, 1, 0)); w = .135 if not lod() else .3
        if lod(): lathe([(w, -.2), (w, h - .1)], M, 12, "oak", .8); continue
        with outline(.010): lathe([(w, -.3), (w * .97, h - .26), (.012, h)], M, 7, "oak", U(.66, .92), .6, a0=U(0, 1), cap=False)
    k = np.radians(np.linspace(-105, -75, 5)); 
    if not lod(): sweep(np.array([((r + .17) * math.cos(a), (r + .17) * math.sin(a), 1.02) for a in k]), (0, 0, 1), .13, .06, "brown", 1.2)
    for i in range(2): a = -math.pi / 2 + math.pi / 12 * (i - .5); solid((r * math.cos(a), r * math.sin(a), .7), (2.0, .28, 1.5), math.degrees(a) + 90)
def dummy():
    """Соломенное чучело для тренировки."""
    node("dummy"); log((0, 0, -.2), (0, 0, 1.75), .10, .10, "brown", 1.2, up=(0, 1, 0)); log((-.62, 0, 1.32), (.62, 0, 1.32), .08, .08); solid((0, 0, .9), (.4, .3, 1.8))
    ball((0, 0, 1.08), .32, "thatch", .95, 1 if lod() else 2, (.85, .62, 1.15), .04); ball((0, 0, 1.72), .17, "canvas", .85, 1 if lod() else 2, (1, .9, 1.1))
    if not lod(): [lathe([(.165, -.03), (.17, .03)], frame((0, 0, z), (1, 0, 0), (0, 1, 0)), 10, "leather", .9, cap=False) for z in ()]; [leaves((s * .62, 0, 1.30), .05, 8, .12, ("#c4a252", "#dabc6c")) for s in (-1, 1)]; lathe([(.36, 0), (.36, .05)], frame((-.62, -.05, 1.15), (1, 0, 0), (0, 0, 1)), 14, "oak", .95); lathe([(.09, 0), (.05, .09)], frame((-.62, -.10, 1.15), (1, 0, 0), (0, 0, 1)), 8, "iron", 1.)
def garden():
    """Грядки: земля в досках, зелень рядами."""
    node("garden"); 
    for k in range(3):
        y = -1.5 + 1.5 * k; cbox((4.2, 1.0, .22), (0, y, .06), "leather", .33, c=.04, hull=False)
        for s in (-1, 1): log((-2.15, y + s * .54, .10), (2.15, y + s * .54, .10), .06, .24, "brown", 1.15)
        for s in (-1, 1): log((s * 2.15, y - .55, .10), (s * 2.15, y + .55, .10), .06, .24, "brown", 1.15)
        if lod(): colour([([(-2, y - .3, .3), (2, y - .3, .3), (2, y + .3, .35), (-2, y + .3, .35)], "#5c8a3a")], "leaf"); continue
        for i in range(11):
            x = -1.9 + .38 * i
            for r in (-.24, .24):
                if k == 0: ball((x, y + r, .26), .14, "leaf", lin("#7fae52") * U(.8, 1.15), 1, (1, 1, .8), .15, True)
                elif k == 1: leaves((x, y + r, .16), .08, 8, .34, ("#4c8a3c", "#5f9a40", "#7aa84a"))
                else: leaves((x, y + r, .16), .10, 6, .2); i % 2 and ball((x, y + r, .24), .10, "copper", 1.05, 1, (1.2, 1.2, .8), 0)
    solid((0, 0, .08), (4.3, 4.2, .2))
def boulder():
    node("boulder"); rock((0, 0, .15), .85, 1.02, (1.2, 1, .75), True); rock((.95, .3, 0), .5, .95, (1, 1.1, .7)); rock((-.7, .55, .0), .42, 1.05, (1.1, 1, .7), True); lod() or leaves((.3, -.75, 0), .7, 40, .3); solid((0, .1, .3), (1.9, 1.5, .9))
def fern():
    """Папоротник."""
    node("fern"); 
    if lod(): return colour([([(-.4, 0, .3), (.4, 0, .3), (0, 0, 0)], "#4c8a3c")], "leaf")
    for i in range(9):
        a = i * .698 + U(-.2, .2); l = U(.55, .85); d = V(math.cos(a), math.sin(a), 0); s = V(-d[1], d[0], 0); q = lambda t: d * l * t + V(0, 0, .62 * l * math.sin(t * 2.2)); c = lin(("#3f7a36", "#5c9a40", "#6ba84c")[i % 3]) * U(.8, 1.15); G = []
        for k in range(9): t = .12 + k * .1; w = .20 * l * math.sin(math.pi * min(1, .25 + t * .75)); G += [([q(t), q(t + .09), q(t + .10) + s * g * w - V(0, 0, .03)], c * U(.85, 1.15)) for g in (-1, 1)]
        colour(G, "leaf")
def mushrooms():
    node("mushrooms")
    for x, y, h, r in ((0, 0, .26, .16), (.24, .10, .17, .11), (-.16, .16, .13, .09), (.08, -.2, .10, .07)):
        M = frame((x, y, 0), (1, 0, 0), (0, 1, 0)); lathe([(r * .38, 0), (r * .28, h)], M, 7, "canvas", 1.); lathe([(r * .3, h - .02), (r, h), (r * .86, h + r * .45), (r * .4, h + r * .75), (.004, h + r * .8)], M, 10, "leather", 1.15, .8)
        if not lod(): [colour([([(x + r * .7 * math.cos(a) + d * math.cos(b), y + r * .7 * math.sin(a) + d * math.sin(b), h + r * .60 + .012 - .5 * d * math.cos(b - a)) for b in np.arange(5) * 1.257], "#f3e9d2")]) for a in (0, 1.3, 2.6, 3.9, 5.2) for d in (r * .16,)]
def flowers():
    node("flowers"); 
    for _ in range(4 if lod() else 16): p = V(mesh.R.gauss(0, .5), mesh.R.gauss(0, .4), 0); lod() or leaves(p, .15, 4, .26); bloom(p + V(0, 0, U(.18, .36)), U(.045, .075))
def wheat():
    """Клочок пшеничного поля 2x2 м."""
    node("wheat"); G = []
    for _ in range(26 if lod() else 170):
        x, y = U(-1, 1), U(-1, 1); h = U(.75, 1.05); b = U(0, 6.3); w = .03 if not lod() else .10; l = V(U(-.10, .16), U(-.1, .1), 0); c = lin(("#d9b04a", "#c89a3a", "#e6c566")[mesh.R.randrange(3)]) * U(.8, 1.15); s = V(math.cos(b), math.sin(b), 0) * w; p = V(x, y, 0); G += [([p - s, p + s, p + l + V(0, 0, h)], c * .75)]
        if not lod(): e = p + l * .9 + V(0, 0, h * .86); G += [([e - s * 1.5, e + V(0, 0, .20) + l * .3, e + s * 1.5, e - V(0, 0, .05)], c * 1.15)]
    colour(G, "leaf")
def bales():
    node("haystack"); haypile(0, 0, 1.35, 1.9); solid((0, 0, .7), (1.9, 1.9, 1.5))
def log_seat():
    node("log_seat")
    with outline(.014): lathe([(.23, 0), (.235, 1.9)], frame((-.95, 0, .22), (0, 0, 1), (0, 1, 0)) if False else frame((-.95, 0, .21), (0, 1, 0), (0, 0, 1)), 10, "brown", 1.1)
    flat([(ap(frame((s * .952, 0, .21), (0, s, 0), (0, 0, 1)), [(.21 * math.cos(a), .21 * math.sin(a), 0) for a in np.arange(12) * .5236]), end_uv(np.array([(math.cos(a), math.sin(a)) for a in np.arange(12) * .5236]), (1., 1.)), tone("end" if False else "oak", 1.1)) for s in (-1, 1)], matof("oak"), False); solid((0, 0, .21), (1.9, .44, .42))
def woodpile():
    node("woodpile"); k = 0
    for r in range(4):
        for i in range(7 - r):
            y = 0; x = -.75 + .25 * i + .125 * r; z = .13 + .215 * r
            if lod(): 
                if i % 3 == 0: cbox((.7, .9, .2), (x + .2, 0, z), "brown", 1.)
                continue
            M = frame((x, -.48 + U(-.04, .04), z), (0, 0, 1), (1, 0, 0)); lathe([(.12, 0), (.12, .95)], M, 7, "brown", U(.8, 1.1), .3, cap=False, a0=U(0, 1)); a = np.arange(7) * 2 * math.pi / 7; [flat([(ap(M, np.c_[.12 * np.cos(a), .12 * np.sin(a), np.full(7, h)])[::s], end_uv(np.c_[np.cos(a), np.sin(a)], (1., 1.))[::s], np.ones(3) * U(.9, 1.15))], "paint", False) for h, s in ((0, -1), (.95, 1))]
    solid((0, 0, .45), (1.9, .95, .9))
def goods():
    """Бочки, ящики и мешки кучкой."""
    node("goods"); barrel(0, 0); barrel(.72, .12, 0, .92); crate(-.75, .05, 0, .62, 8); crate(-.72, .02, .62, .46, -14); sack(.35, -.62); sack(-.25, -.60, 0, .9, .9); solid((0, 0, .45), (2.1, .75, .9))
    if not lod(): bucket(.95, -.5, 0)
def stall():
    """Прилавок под холстом."""
    node("market"); w, d = 2.8, 1.5
    for x in (-w / 2, w / 2):
        for y, h in ((-d / 2, 2.15), (d / 2, 2.65)): log((x, y, -.2), (x, y, h), .11, .11, "brown", 1.2, up=(0, 1, 0)); solid((x, y, 1.1), (.13, .13, 2.2))
    log((-w / 2 - .1, -d / 2, .92), (w / 2 + .1, -d / 2, .92), .09, .1); cbox((w, .85, .07), (0, -d / 2 + .35, .92), "oak", .95); cbox((w - .1, .05, .75), (0, -d / 2 + .02, .5), "oak", .8); solid((0, -d / 2 + .35, .5), (w, .85, 1.))
    n = 6; f = lambda u, v: (-w / 2 - .2 + (w + .4) * u, -d / 2 - .55 + (d + .7) * v, 2.12 + .62 * v - .10 * math.sin(math.pi * v) - .03 * math.cos(u * 6.28 * 3))
    for i in range(n): grid(lambda u, v, i=i: f((i + u) / n, v), 1, 1 if lod() else 4, "leather" if i % 2 else "canvas", 1. if i % 2 else .95, (.5, 2.), both=True)
    if not lod():
        for i in range(4):
            x = -w / 2 + .4 + .66 * i; cbox((.58, .55, .10), (x, -d / 2 + .32, 1.0), "brown", 1.2)
            for k in range(9): ball((x - .18 + .18 * (k % 3), -d / 2 + .16 + .16 * (k // 3), 1.09 + .02 * (k % 2)), .085, ("leather", "thatch", "leaf", "copper")[i], (1.25, 1.1, lin("#7fae52"), 1.1)[i], 1, (1, 1, .9), 0, hull=False)
        lantern((w / 2 - .1, -d / 2 - .1, 1.62), .8, .1)
def tent():
    node("tent"); w, l, h = 2.6, 3.0, 2.0
    for s in (-1, 1): grid(lambda u, v, s=s: (s * w / 2 * v * (1 + .05 * math.sin(math.pi * v)), -l / 2 + l * u, h * (1 - v) + .02 - .07 * math.sin(math.pi * v)), 1 if lod() else 5, 1 if lod() else 5, "canvas", .92, (l, 2.4), both=True)
    flat([(np.array([(-w / 2, l / 2, .02), (w / 2, l / 2, .02), (0, l / 2, h)])[::-1], Tex("canvas", .1).at([0, 1, .5], [0, 0, .1]), tone("canvas", .7))], matof("canvas"), False); log((0, -l / 2 - .25, h + .03), (0, l / 2 + .2, h + .03), .07, .07)
    for y in (-l / 2 - .1, l / 2 + .05): [log((s * .9, y, 0), (-s * .08, y, h + .15), .06, .06) for s in (-1, 1)]
    solid((0, .2, .5), (1.6, l - .4, 1.))
def cat():
    """Кот калачиком."""
    node("cat"); c = "copper"; ball((0, 0, .10), .17, c, .95, 2, (1.25, 1, .62), 0); ball((.15, -.09, .13), .085, c, 1.05, 2, (1.05, 1, .9), 0)
    if lod(): return
    for s in (-1, 1): p = V(.15 + s * .045, -.08, .19); colour([([p + V(-.022, 0, 0), p + V(.022, 0, 0), p + V(s * .012, .0, .055)], np.array([.42, .16, .07]))])
    tube([(-.18, -.02, .06), (-.14, -.17, .05), (0, -.22, .05), (.12, -.20, .06)], [.035, .038, .035, .022], c, 7, .85); [cbox((.012, .2, .006), (-.12 + .06 * i, 0, .205 - .008 * abs(i - 2)), "brown", .7, c=0, hull=False) for i in range(5)]; ball((.19, -.15, .10), .035, "canvas", 1., 1, (1, 1, .8), 0, hull=False)
def garland():
    """Верёвка с флажками и лампочками, 8 м, ось x, середина провисает на 0,7."""
    node("garland"); f = lambda t: V(-4 + 8 * t, 0, -.7 * 4 * t * (1 - t)); 
    if lod(): return colour([([f(i / 8), f((i + .5) / 8), f((i + .25) / 8) - V(0, 0, .25)], PETALS[i % 6]) for i in range(8)], "leaf")
    tube([f(t) for t in np.linspace(0, 1, 13)], .012, "canvas", 4, .6, hull=False)
    for i in range(20): t = (i + .5) / 20; p = f(t); q = f(t + .032); colour([([p, q, (p + q) / 2 - V(0, .03, .27)], lin(("#b8433a", "#d9a441", "#5f8a5a", "#c8b48c", "#4f6f8a")[i % 5]) * U(.8, 1.1))], "leaf")
def stepping():
    """Плоские камни тропинки, 3 штуки по 0,75 м вдоль y."""
    node("stepping")
    for i in range(3): x, y = U(-.15, .15), -.75 + .75 * i; n = 7; a = np.arange(n) * 2 * math.pi / n + U(0, 1); k = [U(.8, 1.1) for _ in a]; P = [(x + .33 * q * math.cos(b), y + .25 * q * math.sin(b)) for q, b in zip(k, a)]; prism(P, .06, frame((0, 0, .0), (1, 0, 0), (0, 1, 0)), "mason", U(1., 1.25), .015, hull=False)
TREES = [("tree_a", 1.45, 16., 3, 7.6), ("tree_b", 1.15, 13.5, 8, 6.4), ("tree_c", 1.75, 19., 15, 9.0)]
def great_wheel():
    """Старое великанское колесо на холме: вросло в землю, часть обода давно осыпалась."""
    node("great_wheel"); R0, cz, n = 13., 8.4, 44; at = lambda r, a, y=0.: (r * math.cos(a), y, cz + r * math.sin(a))
    gone = lambda a: .42 < a % (2 * math.pi) < 1.38
    for i in range(n):                                       # обод: косяки внахлёст
        a = (i + .5) * 2 * math.pi / n; k = 2 * math.pi * R0 / n
        if gone(a) or at(R0, a)[2] < -1.5: continue
        edge = gone(a - .16) or gone(a + .16); M = roty(90 - math.degrees(a))
        cbox((k * .99, 1.5, 1.25 * (.72 if edge else 1)), at(R0 - .6, a), "grey" if "grey" in ROWS else "oak", U(.78, .98), c=.10, rot=M, seg=2.)
        if not lod() and i % 2: cbox((.34, 1.66, 1.4), at(R0 - .6, a), "iron", .8, c=.02, rot=M, hull=False)
        if i % 2 == 0: cbox((k * .5, 1.0, 1.0), at(R0 + .45, a), "oak", U(.7, .9), c=.08, rot=M, seg=2.)
    for i in range(n // 2):                                  # внутренний обод, тоньше
        a = (i + .5) * 4 * math.pi / n
        if gone(a - .1) or at(7.6, a)[2] < -1: continue
        cbox((4 * math.pi * 7.6 / n * .99, .62, .6), at(7.6, a), "oak", U(.75, .95), c=.06, rot=roty(90 - math.degrees(a)), seg=2.)
    for i in range(12):
        a = i * math.pi / 6 + .1
        r = {1: 6.2, 2: 9.4, 3: R0 - 1}.get(i, R0 - 1)       # две спицы обломаны
        if at(r, a)[2] < -4: r = min(r, (cz + 1) / max(.1, -math.sin(a)))
        log(at(1.4, a), at(r, a), .62, .80, "oak", U(.75, .95), up=(0, 1, 0), c=.06, ink=.03)
    lathe([(2.0, -1.1), (2.0, 1.1), (1.2, 1.35), (.7, 1.35)], frame((0, 0, cz), (1, 0, 0), (0, 0, 1)), 14, "brown", .9)
    lathe([(2.08, -.8), (2.08, -.45)], frame((0, 0, cz), (1, 0, 0), (0, 0, 1)), 14, "iron", .8, cap=False); lathe([(2.08, .45), (2.08, .8)], frame((0, 0, cz), (1, 0, 0), (0, 0, 1)), 14, "iron", .8, cap=False)
    for x, y, r in ((-9, -1.6, 1.5), (9.4, 1.4, 1.7), (-10.5, 1.5, 1.2), (5, -2, .9), (11.4, -1.1, 1.0)): rock((x, y, .1), r, .95, moss=True)
    log((7.5, -3.2, .25), (12.5, -5.6, .5), 1.1, .9, "oak", .85, c=.08); solid((0, 0, 4), (22, 1.8, 9))
