"""Рисованный лист материалов дальней деревни: дерево, солома, побелка, кладка, железо, медь, холст.
Выращен из листа паровой повозки: те же мазки и прожилки, чтобы дома и повозка были одного набора.
python3 paint.py <куда положить sheet.jpg>
Лист повторяется по ширине (вдоль волокна), каждая деталь берёт с него свой кусок: один лист на весь набор деталей.
Всё нарисовано кодом: шум, мазки, прожилки. Полосы (сверху вниз) — paint_rows.py, их же читает steam.py."""
import sys, json, os
import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates
from PIL import Image
from paint_rows import *
# Закат в долине рыжий и съедает синее: краска холоднее, чем на картинке, чтобы на солнце цвет совпал с ней.
SUNSET = dict(thatch=(.90, 1.02, 1.30), plaster=(.90, 1.0, 1.30), mason=(.94, 1.0, 1.12), oak=(.86, 1.04, 1.65), brown=(.84, 1.02, 1.6), roof=(.85, 1.03, 1.6), iron=(.90, 1.02, 1.18), steel=(.80, .85, .94), end=(.9, 1.05, 1.5), leather=(.9, .95, 1.1))
rng = np.random.default_rng(11)
def noise(h, su, sv, seed=None):
    """Гладкий шум, повторяется по обеим сторонам; su, sv — размер пятен вдоль и поперёк."""
    r = np.random.default_rng(seed) if seed is not None else rng
    H = max(h, 8); f = np.fft.fft2(r.standard_normal((H, S))); ky = np.fft.fftfreq(H)[:, None]; kx = np.fft.fftfreq(S)[None]
    n = np.fft.ifft2(f * np.exp(-2 * np.pi**2 * ((kx * su)**2 + (ky * sv)**2))).real; return n / n.std()
def hexc(s): return np.array([int(s[i:i + 2], 16) for i in (1, 3, 5)], float)
def ramp(t, stops):
    t = np.clip(t, 0, 1); p = np.linspace(0, 1, len(stops)); C = np.array([hexc(s) for s in stops]); return np.stack([np.interp(t, p, C[:, k]) for k in range(3)], -1)
def poster(t, n, soft=.35):
    """Мягкие ступени тона: видно, что красили кистью."""
    x = np.clip(t, 0, 1) * n; f = np.floor(x); k = x - f; k = np.clip((k - .5) / soft + .5, 0, 1); return (f + k * k * (3 - 2 * k)) / n
def mix(a, b, k): k = np.clip(k, 0, 1)[..., None]; return a * (1 - k) + b * k
def lines(phase, w): return np.clip(1 - np.abs((phase % 1) - .5) / w, 0, 1)

def wood(h, stops, dark, light, seed, knots=9, wear=0.):
    U, V = np.meshgrid(np.arange(S), np.arange(h)); r = np.random.default_rng(seed); warp = noise(h, 260, 60, seed + 1) * 9 + noise(h, 90, 30, seed + 2) * 3.0; spot = np.zeros((h, S)); ringm = np.zeros((h, S))
    for _ in range(knots):
        x, y = r.uniform(0, S), r.uniform(20, h - 20); a, b = r.uniform(9, 17), r.uniform(5, 9); du = (U - x + S / 2) % S - S / 2; dv = V - y; q = (du / (a * 4.6))**2 + (dv / (b * 3.4))**2
        warp += np.sign(dv) * -b * 2.6 * np.exp(-q) * (1 - np.exp(-(dv / 3.)**2)); e = np.sqrt((du / a)**2 + (dv / b)**2); spot = np.maximum(spot, np.clip(1.25 - e, 0, 1)); ringm = np.maximum(ringm, np.clip(1 - np.abs(e - 1.15) / .28, 0, 1))
    v = V + warp; t = .52 + .17 * noise(h, 420, 13, seed + 3) + .11 * noise(h, 120, 5, seed + 4) + .06 * noise(h, 40, 2.2, seed + 5); c = ramp(poster(t, 6), stops)
    # широкие тёплые и холодные мазки
    m = noise(h, 150, 40, seed + 6); c *= (1 + .055 * poster(.5 + m * .25, 4) * 2 - .055)[..., None]; c[..., 0] *= 1 + .02 * noise(h, 200, 60, seed + 7)
    # прожилки: ломаные тёмные линии вдоль волокна, рядом светлая грань
    for per, wd, thr, k in ((34, .040, .25, .62), (17, .045, .75, .42), (59, .035, -.1, .50)):
        ph = v / per + noise(h, 500, 90, seed + int(per)) * .35; on = np.clip((noise(h, 110, 7, seed + int(per) + 40) - thr) * 1.6, 0, 1); L = lines(ph, wd * (1 + .5 * np.clip(noise(h, 60, 9, seed + 90), -1, 1))) * on
        c = mix(c, hexc(dark), L * k); c = mix(c, hexc(light), lines(ph + 2.6 / per, wd * .9) * on * k * .42)
    c = mix(c, hexc(dark), spot * .80); c = mix(c, hexc(dark), ringm * .45)
    if wear: c = mix(c, hexc(light), np.clip(noise(h, 70, 5, seed + 60) - 1.5, 0, 1) * wear)
    return c
def metal(h, stops, seed, rust=None, amt=.0, scr="#c9ccd0", strokes=.5, su=70, sv=26):
    t = .5 + .12 * noise(h, su, sv, seed) + .055 * noise(h, su * .3, sv * .4, seed + 1) + .035 * noise(h, 7, 4, seed + 2); c = ramp(poster(t, 9, .8), stops)
    if rust:
        q = noise(h, 46, 20, seed + 3) + .5 * noise(h, 11, 7, seed + 4); c = mix(c, hexc(rust), np.clip((q - 1.55 + amt) * .8, 0, 1) * .6)
    s = np.clip(noise(h, 34, 1.3, seed + 5) - 1.9, 0, 1) * strokes; c = mix(c, hexc(scr), s); s = np.clip(noise(h, 26, 1.4, seed + 6) - 1.9, 0, 1) * strokes; return mix(c, hexc(stops[0]) * .7, s)
def straw(h, seed):
    """Солома: тонкие стебли вдоль ската, пучками, местами темнее."""
    t = .54 + .13 * noise(h, 330, 26, seed) + .12 * noise(h, 150, 2.6, seed + 1) + .10 * noise(h, 60, 1.3, seed + 2); c = ramp(poster(t, 7, .7), ["#6d5325", "#8c6d31", "#a9873f", "#c4a252", "#dabc6c", "#ecd48c"])
    for k, (thr, a) in enumerate(((1.1, .55), (1.5, .6))): c = mix(c, hexc("#4d3817"), np.clip((noise(h, 110, 1.5, seed + 5 + k) - thr) * 1.8, 0, 1) * a)
    return mix(c, hexc("#f7e6a6"), np.clip((noise(h, 90, 1.2, seed + 9) - 1.5) * 1.8, 0, 1) * .55)
def plaster(h, seed):
    """Побелка по глине: пятна, редкие трещины, кое-где проступает глина."""
    t = .60 + .13 * noise(h, 120, 60, seed) + .07 * noise(h, 26, 16, seed + 1) + .03 * noise(h, 5, 4, seed + 2); c = ramp(poster(t, 7, .6), ["#a8977c", "#bfae92", "#d2c3a6", "#dfd2b8", "#eae0c9"])
    c = mix(c, hexc("#a9835a"), np.clip((noise(h, 40, 22, seed + 3) - 1.75) * 1.5, 0, 1) * .6); q = noise(h, 34, 24, seed + 4); return mix(c, hexc("#7c6850"), np.clip(1 - np.abs(q) / .022, 0, 1) * np.clip(noise(h, 120, 60, seed + 5) - .9, 0, 1) * .7)
def mason(h, seed):
    """Кладка: два ряда грубых камней, повторяется и вдоль, и вверх."""
    r = np.random.default_rng(seed); U, V = np.meshgrid(np.arange(S), np.arange(h)); c = np.zeros((h, S, 3)); wob = noise(h, 26, 26, seed + 1) * 2.4; wo2 = noise(h, 26, 26, seed + 2) * 2.4; H = h // 2; pal = ["#6f6b66", "#7d7872", "#8b867e", "#777069", "#90887c", "#696a6e"]; tex = noise(h, 24, 12, seed + 3); fine = noise(h, 6, 5, seed + 4); base = np.zeros((h, S)); edge = np.zeros((h, S)); lit = np.zeros((h, S))
    for row in range(2):
        x = 0; cuts = []
        while x < S - 90: x += r.uniform(95, 190); cuts.append(min(x, S))
        cuts[-1] = S; a = 0
        for b in cuts:
            u, v = U + wob, V + wo2; y0, y1 = row * H, row * H + H; dx = np.minimum(u - a, b - u); dy = np.minimum(v - y0, y1 - v); d = np.minimum(dx, dy) - np.clip(16 - np.hypot(np.clip(dx, 0, 16), np.clip(dy, 0, 16)) * .8, 0, 5); m = (U >= a - 12) & (U < b + 12) & (V >= y0 - 0) & (V < y1) & (d > -3)
            col = hexc(pal[r.integers(len(pal))]) * r.uniform(.88, 1.14); t = (.5 + .13 * tex + .07 * fine); cc = col * (.72 + .56 * poster(t, 5, .7))[..., None]; k = np.clip(d / 4., 0, 1) * m; c = mix(c, cc, k); lit = np.maximum(lit, np.clip(1 - np.abs(v - y0 - 9) / 5, 0, 1) * k); edge = np.maximum(edge, k); a = b
    c = mix(np.tile(hexc("#3a322c"), (h, S, 1)), c, edge); c = mix(c, hexc("#b9b2a4"), lit * .38); return mix(c, hexc("#5f7a3a"), np.clip((noise(h, 60, 26, seed + 7) - 1.35) * 1.4, 0, 1) * .55)
def sheet():
    A = np.zeros((S, S, 3))
    def put(k, c): y, h = ROWS[k]; assert c.shape[0] == h, k; A[y:y + h] = c
    put("oak", wood(330, ["#855b38", "#99693e", "#aa7747", "#ba8754", "#ca9b68"], "#4e301b", "#dcb582", 100, 9))
    put("brown", wood(270, ["#573c28", "#6a4830", "#7c563a", "#8e6645", "#a07753"], "#35200f", "#bd9469", 300, 8, .3))
    put("roof", wood(230, ["#6b4028", "#825034", "#985f3d", "#ab704a", "#bd845a"], "#3c2113", "#d6a47a", 500, 5, .5))
    put("thatch", straw(250, 1200)); put("plaster", plaster(230, 1300)); put("mason", mason(250, 1400))
    put("iron", metal(130, ["#3f434b", "#50545d", "#61656e", "#747982", "#8a8f97"], 700, "#6d4a37", .15, "#b4bac2", .7))
    put("copper", metal(70, ["#7c3f28", "#96502f", "#ad6340", "#c07a55", "#d29370"], 900, "#5f3524", .2, "#ecc0a0", .5))
    put("brass", metal(60, ["#74511f", "#8f6929", "#aa8236", "#c39b4b", "#dcb96c"], 950, "#5d4320", .2, "#f6e0a0", .5))
    le = .52 + .11 * noise(58, 60, 22, 970) + .06 * noise(58, 14, 9, 971); put("leather", ramp(poster(le, 9, .8), ["#5a1d1c", "#722b26", "#8a3a30", "#a04a3b", "#b35f4a"]))
    ca = .55 + .18 * noise(74, 90, 30, 980) + .08 * noise(74, 5, 2, 981); c = ramp(poster(ca, 5), ["#a3946f", "#b9aa84", "#cbbd98", "#dacdab", "#e8debf"]); c *= (1 + .03 * np.sin(np.arange(S) * np.pi / 2)[None, :, None]); put("canvas", c)
    # торцы досок: кольца, квадраты 96 точек
    y, h = ROWS["end"]; U, V = np.meshgrid(np.arange(S), np.arange(h)); u = U % 96 - 48. ; vv = V - 48.; k = U // 96; rr = np.hypot(u + 9 * np.sin(k * 2.1), vv * 1.15 + 14 * np.cos(k * 1.7)) + noise(h, 9, 9, 990) * 1.8
    c = ramp(poster(.55 + .2 * noise(h, 20, 20, 991), 4), ["#a5713f", "#b98350", "#cb9862", "#dbac78"]); c = mix(c, hexc("#6d4526"), lines(rr / 8.5, .16) * .55); A[y:y + h] = c
    a = np.clip(A / 255, 0, 1); a = np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055)**2.4) * GAIN
    for k, g in SUNSET.items(): y, h = ROWS[k]; a[y:y + h] *= g
    a = np.clip(a, 0, 1); a = np.where(a <= .0031308, a * 12.92, 1.055 * a**(1 / 2.4) - .055)
    return (a * 255 + .5).astype(np.uint8)
if __name__ == "__main__":
    Image.fromarray(sheet()).save(sys.argv[1], quality=91, subsampling=0); print("SHEET", os.path.getsize(sys.argv[1]))
