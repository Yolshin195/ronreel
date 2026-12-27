//! Лепка сеток: бруски с фаской, трубы, точёные фигуры, стены с проёмами,
//! полотна по формуле, листья. Готовых моделей и картинок нет: рисунок коры,
//! соломы и камня считает шейдер по виду поверхности ([`Kind`]).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;

use crate::noise::{noise, Rng};

/// Вид поверхности: целая часть альфы цвета вершины, дробная — затенение.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Cloth = 0,
    Wood = 1,
    Bark = 2,
    Leaf = 3,
    Grass = 4,
    Thatch = 5,
    Plaster = 6,
    Stone = 7,
    Tile = 8,
    Ground = 9,
    Metal = 10,
    Glow = 11,
    Glass = 12,
    Fire = 13,
    Masonry = 14,
    /// Сердцевина куста и кроны: листву на ней рисует шейдер.
    Clump = 15,
}

/// Чем красим: вид, цвет (линейный), разброс яркости по деталям.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub kind: Kind,
    pub color: Vec3,
    pub vary: f32,
}

pub fn paint(kind: Kind, hex: u32) -> Paint {
    Paint { kind, color: crate::noise::rgb(hex), vary: 0.12 }
}

impl Paint {
    pub fn vary(self, vary: f32) -> Self {
        Self { vary, ..self }
    }
    pub fn dim(self, k: f32) -> Self {
        Self { color: self.color * k, ..self }
    }
    pub fn toward(self, c: Vec3, k: f32) -> Self {
        Self { color: self.color.lerp(c, k), ..self }
    }
}

#[derive(Clone)]
pub struct Sculpt {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub col: Vec<[f32; 4]>,
    /// Рисунок поверхности в метрах: v — вдоль волокон.
    pub uv: Vec<[f32; 2]>,
    /// Качание на ветру и число детали 0..1.
    pub uv1: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
    pub at: Transform,
    pub rng: Rng,
    /// Множитель затенения для следующих деталей.
    pub shade: f32,
}

impl Sculpt {
    pub fn new(seed: u64) -> Self {
        Self { pos: vec![], nor: vec![], col: vec![], uv: vec![], uv1: vec![], idx: vec![], at: Transform::IDENTITY, rng: Rng::new(seed), shade: 1.0 }
    }

    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }

    /// Лепить детали в сдвинутых координатах.
    pub fn with(&mut self, t: Transform, f: impl FnOnce(&mut Self)) {
        let old = self.at;
        let from = self.idx.len();
        self.at = old * t;
        f(self);
        self.at = old;
        // зеркало выворачивает грани: возвращаем их лицом наружу
        if t.scale.x * t.scale.y * t.scale.z < 0.0 {
            self.idx[from..].as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn v(&mut self, p: Vec3, n: Vec3, c: Vec3, k: Kind, ao: f32, uv: Vec2, uv1: Vec2) -> u32 {
        let q = self.at.transform_point(p);
        let n = (self.at.rotation * (n / self.at.scale)).normalize_or(Vec3::Y);
        self.pos.push(q.into());
        self.nor.push(n.into());
        self.col.push([c.x, c.y, c.z, k as i32 as f32 + (ao * self.shade).clamp(0.0, 1.0) * 0.95]);
        self.uv.push(uv.into());
        self.uv1.push(uv1.into());
        self.pos.len() as u32 - 1
    }

    /// Та же вершина, но рисунок берёт у `from` со сдвигом.
    fn copy(&mut self, i: u32, from: u32, by: Vec2) -> u32 {
        let (i, f) = (i as usize, from as usize);
        self.pos.push(self.pos[i]);
        self.nor.push(self.nor[i]);
        self.col.push(self.col[i]);
        self.uv.push((Vec2::from(self.uv[f]) + by).into());
        self.uv1.push(self.uv1[i]);
        self.pos.len() as u32 - 1
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.idx.extend([a, b, c, a, c, d]);
    }

    fn tone(&mut self, p: Paint) -> (Vec3, f32) {
        let s = self.rng.f();
        (p.color * (1.0 + (s - 0.5) * 2.0 * p.vary), s)
    }

    /// Плоский четырёхугольник, `uv` в метрах от первой точки.
    pub fn face(&mut self, q: [Vec3; 4], p: Paint, ao: f32) {
        self.face2(q, p, ao, ao);
    }

    /// То же, но у первых двух точек своё затенение, у вторых своё.
    pub fn face2(&mut self, q: [Vec3; 4], p: Paint, ao0: f32, ao1: f32) {
        let (c, s) = self.tone(p);
        let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(Vec3::Y);
        let (w, h) = (q[0].distance(q[1]), q[0].distance(q[3]));
        let o = Vec2::new(s * 37.0, s * 91.0);
        let i: Vec<u32> = [(0, 0.0, 0.0), (1, w, 0.0), (2, w, h), (3, 0.0, h)].iter().map(|&(k, u, v)| self.v(q[k], n, c, p.kind, if k < 2 { ao0 } else { ao1 }, o + Vec2::new(u, v), Vec2::new(0.0, s))).collect();
        self.quad(i[0], i[1], i[2], i[3]);
    }

    /// Брусок с фаской: середина, полный размер, поворот. Волокна — вдоль длинной стороны.
    pub fn block(&mut self, at: Vec3, size: Vec3, rot: Quat, p: Paint) {
        self.block_ao(at, size, rot, p, 1.0);
    }

    pub fn block_ao(&mut self, at: Vec3, size: Vec3, rot: Quat, p: Paint, ao: f32) {
        let (c, s) = self.tone(p);
        let h = size * 0.5;
        let b = (size.min_element() * 0.16).min(0.035);
        let long = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
        let base = self.pos.len() as u32;
        let o = Vec2::new(s * 37.0, s * 91.0);
        // по три вершины на угол: каждая своей грани
        for i in 0..8 {
            let sg = Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 });
            for a in 0..3 {
                let mut q = sg * (h - Vec3::splat(b));
                q[a] = sg[a] * h[a];
                let mut n = Vec3::ZERO;
                n[a] = sg[a];
                let across = (0..3).find(|k| *k != a && *k != long).unwrap_or((a + 1) % 3);
                let along = if long == a { (a + 2) % 3 } else { long };
                let uv = o + Vec2::new(q[across] + a as f32 * 1.7, q[along]);
                self.v(at + rot * q, rot * n, c, p.kind, ao, uv, Vec2::new(0.0, s));
            }
        }
        let id = |i: u32, a: u32| base + i * 3 + a;
        for a in 0..3u32 {
            let (u, w) = (1 << ((a + 1) % 3), 1 << ((a + 2) % 3));
            for side in 0..2u32 {
                let k = side << a;
                let f = [k, k | u, k | u | w, k | w];
                self.quad(id(f[0], a), id(f[1], a), id(f[2], a), id(f[3], a));
            }
            // фаски вдоль оси a
            let (b1, b2) = ((a + 1) % 3, (a + 2) % 3);
            for m in 0..4u32 {
                let k = (m & 1) << b1 | (m >> 1) << b2;
                let e = k | 1 << a;
                // свои вершины: рисунок продолжает грань, а не прыгает на соседнюю
                let side = Vec2::X * b * 1.4;
                let q = [(id(k, b1), Vec2::ZERO), (id(e, b1), Vec2::ZERO), (id(e, b2), side), (id(k, b2), side)];
                let from = [id(k, b1), id(e, b1), id(e, b1), id(k, b1)];
                let i: [u32; 4] = std::array::from_fn(|j| self.copy(q[j].0, from[j], q[j].1));
                self.quad(i[0], i[1], i[2], i[3]);
            }
        }
        for i in 0..8 {
            let t: [u32; 3] = std::array::from_fn(|a| self.copy(id(i, a as u32), id(i, 0), Vec2::ZERO));
            self.tri(t[0], t[1], t[2]);
        }
    }

    /// Балка от точки до точки: ширина (вбок) и высота (вдоль `up`).
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, up: Vec3, p: Paint) {
        let d = b - a;
        let y = d.normalize_or(Vec3::Y);
        let x = y.cross(up).normalize_or(y.any_orthonormal_vector());
        let rot = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        self.block((a + b) * 0.5, Vec3::new(w, d.length(), h), rot, p);
    }

    /// Труба по точкам. `shape(угол, доля длины)` множит радиус.
    pub fn tube(&mut self, path: &[Vec3], radii: &[f32], n: usize, p: Paint, caps: bool, shape: impl Fn(f32, f32) -> f32) {
        let m = path.len();
        if m < 2 {
            return;
        }
        let (c, s) = self.tone(p);
        let mut frame = (path[1] - path[0]).normalize_or(Vec3::Y).any_orthonormal_vector();
        let mut rings: Vec<Vec<Vec3>> = vec![];
        let mut along = vec![0.0];
        for i in 0..m {
            let d = (path[(i + 1).min(m - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
            frame = (frame - d * frame.dot(d)).normalize_or(d.any_orthonormal_vector());
            let side = d.cross(frame);
            let t = i as f32 / (m - 1) as f32;
            rings.push((0..=n).map(|k| {
                let a = (k % n) as f32 / n as f32 * TAU;
                path[i] + (frame * a.cos() + side * a.sin()) * radii[i] * shape(a, t)
            }).collect());
            if i > 0 {
                along.push(along[i - 1] + path[i].distance(path[i - 1]));
            }
        }
        let girth = radii.iter().cloned().fold(0.0, f32::max) * TAU;
        let base = self.pos.len() as u32;
        for i in 0..m {
            for k in 0..=n {
                let q = rings[i][k];
                let dv = rings[(i + 1).min(m - 1)][k] - rings[i.saturating_sub(1)][k];
                let du = rings[i][(k % n) + 1] - rings[i][(k % n + n - 1) % n];
                let nn = du.cross(dv).normalize_or((q - path[i]).normalize_or(Vec3::Y));
                let nn = if nn.dot(q - path[i]) < 0.0 && caps { -nn } else { nn };
                let uv = Vec2::new(k as f32 / n as f32 * girth + s * 37.0, along[i] + s * 91.0);
                self.v(q, nn, c, p.kind, 1.0, uv, Vec2::new(0.0, s));
            }
        }
        let w = n as u32 + 1;
        for i in 0..m as u32 - 1 {
            for k in 0..n as u32 {
                let a = base + i * w + k;
                self.quad(a, a + 1, a + w + 1, a + w);
            }
        }
        if caps {
            for (i, sg) in [(0, -1.0), (m - 1, 1.0)] {
                let d = (path[(i + 1).min(m - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y) * sg;
                let o = self.v(path[i], d, c, p.kind, 1.0, Vec2::new(s, 0.0), Vec2::new(0.0, s));
                let ring: Vec<u32> = (0..n).map(|k| self.v(rings[i][k], d, c, p.kind, 1.0, Vec2::new(k as f32 * 0.02, radii[i]), Vec2::new(0.0, s))).collect();
                for k in 0..n {
                    self.tri(o, ring[k], ring[(k + 1) % n]);
                }
            }
        }
    }

    pub fn rod(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, n: usize, p: Paint) {
        self.tube(&[a, b], &[r0, r1], n, p, true, |_, _| 1.0);
    }

    /// Точёная фигура вокруг оси Y: (радиус, высота). Острые изломы остаются острыми.
    pub fn lathe(&mut self, at: Vec3, rot: Quat, prof: &[(f32, f32)], n: usize, p: Paint) {
        let (c, s) = self.tone(p);
        let mut along = 0.0;
        for w in prof.windows(2) {
            let ((r0, y0), (r1, y1)) = (w[0], w[1]);
            let l = (r1 - r0).hypot(y1 - y0);
            if l < 1e-5 {
                continue;
            }
            let (nr, ny) = ((y1 - y0) / l, -(r1 - r0) / l);
            let base = self.pos.len() as u32;
            for k in 0..=n {
                let a = k as f32 / n as f32 * TAU;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                let nn = rot * (d * nr + Vec3::Y * ny);
                let u = k as f32 / n as f32 * TAU * r0.max(r1) + s * 37.0;
                self.v(at + rot * (d * r0 + Vec3::Y * y0), nn, c, p.kind, 1.0, Vec2::new(u, along + s * 91.0), Vec2::new(0.0, s));
                self.v(at + rot * (d * r1 + Vec3::Y * y1), nn, c, p.kind, 1.0, Vec2::new(u, along + l + s * 91.0), Vec2::new(0.0, s));
            }
            for k in 0..n as u32 {
                let a = base + k * 2;
                self.quad(a, a + 1, a + 3, a + 2);
            }
            along += l;
        }
    }

    /// Шар с буграми: камень, куст, крона внутри.
    #[allow(clippy::too_many_arguments)]
    pub fn blob(&mut self, at: Vec3, r: Vec3, detail: u32, bump: f32, freq: f32, p: Paint, ao: impl Fn(Vec3) -> f32, sway: f32) {
        let (c, s) = self.tone(p);
        let ico = Sphere::new(1.0).mesh().ico(detail).unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)) = ico.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
        let Some(ix) = ico.indices() else { return };
        let ix: Vec<usize> = ix.iter().collect();
        let o = Vec3::splat(s * 173.0);
        let q: Vec<Vec3> = ps.iter().map(|v| {
            let v = Vec3::from(*v);
            v * r * (1.0 + (noise(v * freq + o) - 0.5) * 2.0 * bump)
        }).collect();
        let mut n = vec![Vec3::ZERO; q.len()];
        for t in ix.chunks(3) {
            let k = (q[t[1]] - q[t[0]]).cross(q[t[2]] - q[t[0]]);
            for i in t {
                n[*i] += k;
            }
        }
        // у шара из икосаэдра на швах вершины двоятся: сглаживаем направлением от центра
        let base = self.pos.len() as u32;
        for (i, v) in q.iter().enumerate() {
            let d = Vec3::from(ps[i]);
            let nn = (n[i].normalize_or(d) + d * 0.35).normalize();
            self.v(at + *v, nn, c, p.kind, ao(d), Vec2::new(v.x + v.z * 0.7, v.y + v.z * 0.4) + s * 37.0, Vec2::new(sway, s));
        }
        self.idx.extend(ix.iter().map(|i| base + *i as u32));
    }

    /// Полотно по формуле: `f(u, v)` для u, v в 0..1. `thick` — толщина вниз по нормали.
    #[allow(clippy::too_many_arguments)]
    pub fn sheet(&mut self, nu: usize, nv: usize, p: Paint, thick: f32, uv: Vec2, f: impl Fn(f32, f32) -> Vec3) {
        let (c, s) = self.tone(p);
        let e = 0.004;
        let g = |i: usize, k: usize| {
            let (u, v) = (i as f32 / nu as f32, k as f32 / nv as f32);
            let q = f(u, v);
            let (u0, u1, v0, v1) = ((u - e).max(0.0), (u + e).min(1.0), (v - e).max(0.0), (v + e).min(1.0));
            let n = (f(u, v1) - f(u, v0)).cross(f(u1, v) - f(u0, v)).normalize_or(Vec3::Y);
            (q, n, Vec2::new(u * uv.x, v * uv.y) + s * 37.0)
        };
        let base = self.pos.len() as u32;
        let sides: &[f32] = if thick > 0.0 { &[0.0, 1.0] } else { &[0.0] };
        for side in sides {
            for k in 0..=nv {
                for i in 0..=nu {
                    let (q, n, t) = g(i, k);
                    self.v(q - n * thick * *side, if *side > 0.0 { -n } else { n }, c, p.kind, if *side > 0.0 { 0.45 } else { 1.0 }, t, Vec2::new(0.0, s));
                }
            }
        }
        let w = nu as u32 + 1;
        let layer = w * (nv as u32 + 1);
        for l in 0..sides.len() as u32 {
            for k in 0..nv as u32 {
                for i in 0..nu as u32 {
                    let a = base + l * layer + k * w + i;
                    self.quad(a, a + 1, a + w + 1, a + w);
                }
            }
        }
        if thick > 0.0 {
            let rim: Vec<(usize, usize)> = (0..nu).map(|i| (i, 0)).chain((0..nv).map(|k| (nu, k))).chain((0..nu).map(|i| (nu - i, nv))).chain((0..nv).map(|k| (0, nv - k))).collect();
            for (j, a) in rim.iter().enumerate() {
                let b = rim[(j + 1) % rim.len()];
                let (qa, na, ta) = g(a.0, a.1);
                let (qb, nb, tb) = g(b.0, b.1);
                let n = (qb - qa).cross(na).normalize_or(Vec3::Y);
                let n = if n.dot(qa - f(0.5, 0.5)) < 0.0 { -n } else { n };
                // торец: волокна поперёк
                let i = [
                    self.v(qa, n, c * 0.92, p.kind, 0.9, ta, Vec2::new(0.0, s)),
                    self.v(qb, n, c * 0.92, p.kind, 0.9, tb, Vec2::new(0.0, s)),
                    self.v(qb - nb * thick, n, c * 0.8, p.kind, 0.6, tb + thick, Vec2::new(0.0, s)),
                    self.v(qa - na * thick, n, c * 0.8, p.kind, 0.6, ta + thick, Vec2::new(0.0, s)),
                ];
                self.quad(i[0], i[1], i[2], i[3]);
            }
        }
    }

    /// Лист: ромб от черешка `a` вдоль `d`, шириной `w`; `n` — куда «смотрит» для света.
    #[allow(clippy::too_many_arguments)]
    pub fn leaf(&mut self, a: Vec3, d: Vec3, side: Vec3, w: f32, n: Vec3, c: Vec3, kind: Kind, ao: f32, sway: f32) {
        let s = self.rng.f();
        let up = d.cross(side).normalize_or(Vec3::Y) * w * 0.25;
        let m = a + d * 0.45;
        let t = Vec2::new(sway, s);
        let i = [
            self.v(a, n, c * 0.82, kind, ao, Vec2::new(0.5, 0.0), Vec2::new(sway * 0.6, s)),
            self.v(m + side * w * 0.5 + up, n, c, kind, ao, Vec2::new(1.0, 0.45), t),
            self.v(a + d, n, c * 1.12, kind, ao, Vec2::new(0.5, 1.0), t),
            self.v(m - side * w * 0.5 + up, n, c, kind, ao, Vec2::new(0.0, 0.45), t),
        ];
        self.quad(i[0], i[1], i[2], i[3]);
    }

    pub fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.uv1)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Проём в стене: от `x0` до `x1`, низ, верх; `arch` — насколько скруглён верх (0..1).
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub arch: f32,
}

impl Hole {
    pub fn new(mid: f32, width: f32, y0: f32, y1: f32, arch: f32) -> Self {
        Self { x0: mid - width / 2.0, x1: mid + width / 2.0, y0, y1, arch }
    }
    pub fn mid(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }
    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }
    /// Верх проёма над `x`.
    pub fn top(&self, x: f32) -> f32 {
        let r = self.width() / 2.0;
        let k = ((x - self.mid()) / r).clamp(-1.0, 1.0);
        self.y1 - r * self.arch * (1.0 - (1.0 - k * k).sqrt())
    }
    /// Контур проёма: снизу слева вверх и вниз направо.
    pub fn outline(&self, n: usize) -> Vec<Vec2> {
        let mut o = vec![Vec2::new(self.x0, self.y0)];
        o.extend((0..=n).map(|i| {
            let x = self.mid() - self.width() / 2.0 * (i as f32 / n as f32 * std::f32::consts::PI).cos();
            Vec2::new(x, self.top(x))
        }));
        o.push(Vec2::new(self.x1, self.y0));
        o
    }
}

impl Sculpt {
    /// Стена вдоль X от `x0` до `x1`, наружу смотрит +Z, толщина уходит в −Z.
    /// `top(x)` — верхний край. Проёмы насквозь, с откосами.
    #[allow(clippy::too_many_arguments)]
    pub fn wall(&mut self, x0: f32, x1: f32, y0: f32, top: impl Fn(f32) -> f32, thick: f32, holes: &[Hole], out: Paint, inside: Paint) {
        let mut xs = vec![x0, x1];
        let n = ((x1 - x0) / 0.4).ceil() as usize;
        xs.extend((1..n).map(|i| x0 + (x1 - x0) * i as f32 / n as f32));
        for h in holes {
            xs.extend(h.outline(14).iter().map(|p| p.x));
        }
        // дощатая сторона: у каждой доски свой тон
        let planks = out.kind == Kind::Wood || inside.kind == Kind::Wood;
        const PLANK: f32 = 0.17;
        if planks {
            xs.extend(((x0 / PLANK).ceil() as i32..=(x1 / PLANK).floor() as i32).map(|i| i as f32 * PLANK));
        }
        xs.sort_by(f32::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let s = self.rng.f() * 53.0;
        for w in xs.windows(2) {
            let (a, b) = (w[0], w[1]);
            let m = (a + b) * 0.5;
            let mut spans = vec![(y0, y0, top(a), top(b))];
            for h in holes.iter().filter(|h| m > h.x0 && m < h.x1) {
                let mut next = vec![];
                for (la, lb, ta, tb) in spans {
                    if h.y0 > la + 1e-3 {
                        next.push((la, lb, h.y0, h.y0));
                    }
                    next.push((h.top(a), h.top(b), ta, tb));
                }
                spans = next;
            }
            for (la, lb, ta, tb) in spans {
                if ta - la < 1e-3 && tb - lb < 1e-3 {
                    continue;
                }
                for (z, sg, p) in [(0.0, 1.0, out), (-thick, -1.0, inside)] {
                    // у земли и под крышей темнее
                    let ao = |y: f32, x: f32| if sg > 0.0 { 0.62 + 0.38 * ((y - y0) / 0.7).clamp(0.0, 1.0).min((top(x) - y) / 0.6 + 0.25).min(1.0) } else { 0.62 };
                    let t = if p.kind == Kind::Wood { noise(Vec3::new((m / PLANK).floor() * 3.7, 0.5, s + sg)) } else { 0.5 };
                    let color = p.color * (0.72 + 0.56 * t);
                    let q = [(a, la), (b, lb), (b, tb), (a, ta)];
                    let i = q.map(|(x, y)| self.v(Vec3::new(x, y, z), Vec3::Z * sg, color, p.kind, ao(y, x), Vec2::new(x + s + t * 9.0, y + t * 5.0), Vec2::new(0.0, t)));
                    self.quad(i[0], i[1], i[2], i[3]);
                }
            }
        }
        for h in holes {
            let mut o = h.outline(14);
            o.push(o[0]);
            for w in o.windows(2) {
                let (a, b) = (w[0].extend(0.0), w[1].extend(0.0));
                let back = Vec3::NEG_Z * thick;
                self.face([a, b, b + back, a + back], out.dim(0.8).vary(0.0), 0.7);
            }
        }
    }

    /// Рама вокруг проёма брусками по контуру (плоскость XY, выступает в +Z).
    pub fn trim(&mut self, h: &Hole, w: f32, d: f32, z: f32, sill: bool, p: Paint) {
        let o = h.outline(10);
        for k in o.windows(2) {
            let (a, b) = (k[0], k[1]);
            if a.distance(b) < 1e-3 {
                continue;
            }
            let t = (b - a).normalize();
            let n = Vec2::new(-t.y, t.x) * w * 0.5;
            let grow = t * w * 0.18;
            self.beam((a + n - grow).extend(z), (b + n + grow).extend(z), d, w, Vec3::new(n.x, n.y, 0.0), p);
        }
        if sill {
            self.block(Vec3::new(h.mid(), h.y0 - w * 0.4, z + d * 0.3), Vec3::new(h.width() + w * 3.0, w * 0.8, d * 1.7), Quat::IDENTITY, p);
        }
    }

    /// Стекло в проёме: ромбы и свинец рисует шейдер. `stained` — цветное.
    pub fn glass(&mut self, h: &Hole, z: f32, stained: bool, c: Vec3) {
        let o = h.outline(14);
        let mid = Vec3::new(h.mid(), (h.y0 + h.y1) * 0.5, z);
        let s = Vec2::new(if stained { 1.0 } else { 0.0 }, 0.5);
        let uv = |p: Vec3| Vec2::new(p.x - h.mid(), p.y - h.y0);
        let m = self.v(mid, Vec3::Z, c, Kind::Glass, 1.0, uv(mid), s);
        let ring: Vec<u32> = o.iter().map(|p| self.v(p.extend(z), Vec3::Z, c, Kind::Glass, 1.0, uv(p.extend(z)), s)).collect();
        for i in 0..ring.len() {
            self.tri(m, ring[i], ring[(i + 1) % ring.len()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_is_closed_and_faces_out() {
        let mut s = Sculpt::new(1);
        s.block(Vec3::ZERO, Vec3::new(1.0, 2.0, 0.5), Quat::IDENTITY, paint(Kind::Wood, 0x886644));
        assert_eq!(s.pos.len(), 24 + 48 + 24);
        assert_eq!(s.tris(), 12 + 24 + 8);
        for (p, n) in s.pos.iter().zip(&s.nor) {
            assert!(Vec3::from(*p).dot(Vec3::from(*n)) > 0.0);
        }
    }

    #[test]
    fn wall_leaves_the_hole_open() {
        let mut s = Sculpt::new(1);
        let h = Hole::new(0.0, 1.0, 0.0, 2.0, 1.0);
        let p = paint(Kind::Plaster, 0xffffff);
        s.wall(-3.0, 3.0, 0.0, |_| 3.0, 0.1, &[h], p, p);
        // ни одна грань передней стороны не лежит посреди проёма
        for t in s.idx.chunks(3) {
            let m = t.iter().map(|i| Vec3::from(s.pos[*i as usize])).sum::<Vec3>() / 3.0;
            if t.iter().all(|i| s.pos[*i as usize][2] == 0.0) {
                assert!(m.x.abs() > 0.49 || m.y > 1.4, "{m}");
            }
        }
    }
}
