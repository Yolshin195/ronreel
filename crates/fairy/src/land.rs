//! План места и земля. Высоту берём у самой долины, прямо из её квадратов:
//! рельеф может поменяться, лес ляжет на новый. Координаты места: x вправо,
//! z на зрителя, середина — [`CENTER`], ноль высоты — [`Land::base`].

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use crate::mesh::{paint, Kind, Sculpt};
use crate::noise::{fbm2, noise, rgb, ss, Rng};

/// Середина места на карте долины (x, z): ровный луг к востоку от кольца.
pub const CENTER: Vec2 = Vec2::new(172.0, -66.0);
/// Полуоси места, м.
pub const HALF: Vec2 = Vec2::new(62.0, 45.0);

/// Просёлок от кольцевой дороги до первых деревьев.
pub const DRIVE: &[Vec2] = &[Vec2::new(-99.5, 36.5), Vec2::new(-92.0, 38.0), Vec2::new(-82.0, 36.0), Vec2::new(-74.0, 29.0), Vec2::new(-65.0, 22.0), Vec2::new(-54.0, 16.5)];
/// Улочка: с просёлка мимо домов на колёсах и дальше между хижинами.
pub const STREET: &[Vec2] = &[
    Vec2::new(-54.0, 16.5), Vec2::new(-42.0, 13.0), Vec2::new(-28.0, 10.0), Vec2::new(-14.0, 8.6), Vec2::new(0.0, 8.0), Vec2::new(11.0, 7.0), Vec2::new(17.5, 2.0),
    Vec2::new(20.5, -5.0), Vec2::new(22.0, -14.0), Vec2::new(24.5, -26.0), Vec2::new(27.0, -36.5),
];
/// Тропинки: ломаная и полуширина.
pub const TRAILS: &[(&[Vec2], f32)] = &[
    (&[Vec2::new(-20.0, 9.0), Vec2::new(-19.0, 0.0), Vec2::new(-15.0, -9.0), Vec2::new(-13.0, -18.0)], 1.1),
    (&[Vec2::new(-2.6, 8.0), Vec2::new(-2.6, 3.0)], 1.0),
    (&[Vec2::new(22.0, -14.0), Vec2::new(26.0, -13.6), Vec2::new(28.5, -12.7)], 0.8),
    (&[Vec2::new(21.5, -17.5), Vec2::new(17.0, -19.0), Vec2::new(15.2, -19.6)], 0.8),
    (&[Vec2::new(24.5, -27.0), Vec2::new(29.0, -27.0), Vec2::new(31.0, -27.0)], 0.8),
    (&[Vec2::new(26.0, -32.0), Vec2::new(21.0, -33.0), Vec2::new(18.6, -33.6)], 0.8),
];

/// Лагерь: костёр и утоптанный круг.
pub const CAMP: Vec2 = Vec2::new(-14.0, -23.0);
/// Круг для поединков.
pub const RING: Vec2 = Vec2::new(-25.0, -11.0);

fn catmull(p: &[Vec2]) -> Vec<Vec2> {
    let at = |i: i32| p[i.clamp(0, p.len() as i32 - 1) as usize];
    let mut o = vec![];
    for i in 0..p.len() as i32 - 1 {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for k in 0..8 {
            let t = k as f32 / 8.0;
            o.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    o.push(p[p.len() - 1]);
    o
}

/// Расстояние до ломаной и на сколько точка справа от неё.
pub fn to_line(l: &[Vec2], p: Vec2) -> (f32, f32) {
    let mut best = (f32::MAX, 0.0);
    for w in l.windows(2) {
        let d = w[1] - w[0];
        let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let q = p - w[0] - d * t;
        if q.length() < best.0 {
            best = (q.length(), q.dot(Vec2::new(-d.y, d.x).normalize_or_zero()));
        }
    }
    best
}

/// Высоты долины вокруг места сеткой полметра, в координатах места.
pub struct Land {
    pub base: f32,
    raw: Vec<f32>,
    soft: Vec<f32>,
    pub street: Vec<Vec2>,
    pub drive: Vec<Vec2>,
}

const X0: f32 = -108.0;
const Z0: f32 = -100.0;
const STEP: f32 = 0.5;
const NX: usize = 360;
const NZ: usize = 300;

/// Насколько далеко от середины: 1 — край места.
pub fn edge(p: Vec2) -> f32 {
    (p / HALF).length()
}

pub fn triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
    let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return vec![] };
    let at = |i: usize| Vec3::from(p[i]);
    match mesh.indices() {
        Some(ix) => ix.iter().collect::<Vec<_>>().chunks_exact(3).map(|t| [at(t[0]), at(t[1]), at(t[2])]).collect(),
        None => (0..p.len() / 3).map(|i| [at(i * 3), at(i * 3 + 1), at(i * 3 + 2)]).collect(),
    }
}

impl Land {
    /// `tris` — земля долины в мировых координатах.
    pub fn new(tris: &[[Vec3; 3]]) -> Self {
        let mut raw = vec![f32::NAN; NX * NZ];
        for t in tris {
            let q = t.map(|v| Vec2::new((v.x - CENTER.x - X0) / STEP, (v.z - CENTER.y - Z0) / STEP));
            let (lo, hi) = (q[0].min(q[1]).min(q[2]), q[0].max(q[1]).max(q[2]));
            let den = (q[1] - q[0]).perp_dot(q[2] - q[0]);
            if den.abs() < 1e-6 || hi.x < 0.0 || hi.y < 0.0 {
                continue;
            }
            for z in lo.y.ceil().max(0.0) as usize..=(hi.y.floor().max(0.0) as usize).min(NZ - 1) {
                for x in lo.x.ceil().max(0.0) as usize..=(hi.x.floor().max(0.0) as usize).min(NX - 1) {
                    let p = Vec2::new(x as f32, z as f32);
                    let u = (p - q[0]).perp_dot(q[2] - q[0]) / den;
                    let v = (q[1] - q[0]).perp_dot(p - q[0]) / den;
                    if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 {
                        let y = t[0].y + (t[1].y - t[0].y) * u + (t[2].y - t[0].y) * v;
                        let c = &mut raw[z * NX + x];
                        *c = if c.is_nan() { y } else { c.max(y) };
                    }
                }
            }
        }
        let known: Vec<f32> = raw.iter().copied().filter(|v| !v.is_nan()).collect();
        let mean = known.iter().sum::<f32>() / known.len().max(1) as f32;
        for v in &mut raw {
            if v.is_nan() {
                *v = mean;
            }
        }
        let mut soft = raw.clone();
        for _ in 0..40 {
            let old = soft.clone();
            for z in 1..NZ - 1 {
                for x in 1..NX - 1 {
                    let i = z * NX + x;
                    soft[i] = old[i] * 0.4 + 0.15 * (old[i - 1] + old[i + 1] + old[i - NX] + old[i + NX]);
                }
            }
        }
        let mut s = Self { base: 0.0, raw, soft, street: catmull(STREET), drive: catmull(DRIVE) };
        s.base = s.grid(&s.soft, Vec2::new(2.0, 2.0));
        s
    }

    fn grid(&self, g: &[f32], p: Vec2) -> f32 {
        let (x, z) = (((p.x - X0) / STEP).clamp(0.0, NX as f32 - 1.01), ((p.y - Z0) / STEP).clamp(0.0, NZ as f32 - 1.01));
        let (i, k) = (x as usize, z as usize);
        let (u, v) = (x - i as f32, z - k as f32);
        let a = |i: usize, k: usize| g[k * NX + i];
        (a(i, k) * (1.0 - u) + a(i + 1, k) * u) * (1.0 - v) + (a(i, k + 1) * (1.0 - u) + a(i + 1, k + 1) * u) * v
    }

    /// Земля долины под точкой, как была до нас.
    pub fn valley(&self, p: Vec2) -> f32 {
        self.grid(&self.raw, p) - self.base
    }

    /// Расстояние до края утоптанного: меньше нуля — на дороге.
    pub fn off_path(&self, p: Vec2) -> f32 {
        let mut d = to_line(&self.street, p).0 - 2.1;
        d = d.min(to_line(&self.drive, p).0 - 1.8);
        for (l, w) in TRAILS {
            d = d.min(to_line(l, p).0 - w);
        }
        d = d.min(p.distance(CAMP) - 4.6).min(p.distance(RING) - 4.2);
        // площадка перед домами на колёсах
        d.min(((p - Vec2::new(1.0, 4.4)) / Vec2::new(10.0, 3.0)).length() * 3.0 - 3.0 + (fbm2(p.x * 0.45, p.y * 0.45 + 9.0) - 0.5) * 2.6)
    }

    pub fn h(&self, p: Vec2) -> f32 {
        let e = edge(p);
        let raw = self.valley(p);
        let soft = self.grid(&self.soft, p) - self.base;
        // посередине почти ровно, к краю — как в долине
        let c = 1.0 - ss(0.45, 0.85, ((p - Vec2::new(6.0, -8.0)) / Vec2::new(46.0, 38.0)).length());
        let mut y = soft * (1.0 - c * 0.9);
        let off = self.off_path(p);
        let rough = ss(-0.5, 3.5, off);
        y += (fbm2(p.x * 0.16, p.y * 0.16) - 0.5) * 1.5 * rough * ss(6.0, 14.0, (p - Vec2::new(3.0, 1.0)).length());
        y += (fbm2(p.x * 0.9, p.y * 0.9) - 0.5) * 0.16 * (0.35 + 0.65 * rough) - 0.07 * (1.0 - ss(-1.2, 0.6, off));
        // ровные места под домами
        for (q, r) in crate::plan::flats() {
            let k = 1.0 - ss(r, r + 2.5, p.distance(q));
            y += (self.flat_y(q) - y) * k;
        }
        // площадка домов на колёсах: колёса стоят на нуле
        let k = 1.0 - ss(1.0, 1.35, ((p - Vec2::new(1.5, 1.8)) / Vec2::new(12.5, 3.8)).length());
        y *= 1.0 - 0.9 * k;
        let k = ss(0.80, 0.93, e);
        y = y * (1.0 - k) + (raw + 0.07) * k;
        y - 0.6 * ss(0.965, 1.0, e)
    }

    fn flat_y(&self, q: Vec2) -> f32 {
        let c = 1.0 - ss(0.45, 0.85, ((q - Vec2::new(6.0, -8.0)) / Vec2::new(46.0, 38.0)).length());
        (self.grid(&self.soft, q) - self.base) * (1.0 - c * 0.9)
    }

    pub fn at(&self, x: f32, z: f32) -> Vec3 {
        Vec3::new(x, self.h(Vec2::new(x, z)), z)
    }

    pub fn normal(&self, p: Vec2) -> Vec3 {
        let e = 0.3;
        Vec3::new(self.h(p - Vec2::X * e) - self.h(p + Vec2::X * e), 2.0 * e, self.h(p - Vec2::Y * e) - self.h(p + Vec2::Y * e)).normalize()
    }
}

pub const TILES: (i32, i32) = (6, 5);

/// Земля кусками, чтобы за спиной не рисовать.
pub fn ground(land: &Land, dark: &dyn Fn(Vec2) -> f32) -> Vec<Mesh> {
    let step = 0.4;
    let (w, d) = (HALF.x * 2.0 / TILES.0 as f32, HALF.y * 2.0 / TILES.1 as f32);
    let mut out = vec![];
    for tz in 0..TILES.1 {
        for tx in 0..TILES.0 {
            let mut s = Sculpt::new(1000 + (tz * 10 + tx) as u64);
            let (nx, nz) = ((w / step).ceil() as i32, (d / step).ceil() as i32);
            let o = Vec2::new(tx as f32 * w, tz as f32 * d) - HALF;
            let p = |i: i32, k: i32| o + Vec2::new(i as f32 / nx as f32 * w, k as f32 / nz as f32 * d);
            // высоты с запасом в одну клетку: нормали без швов
            let hs: Vec<f32> = (-1..=nz + 1).flat_map(|k| (-1..=nx + 1).map(move |i| (i, k))).map(|(i, k)| land.h(p(i, k))).collect();
            let hh = |i: i32, k: i32| hs[((k + 1) * (nx + 3) + i + 1) as usize];
            for k in 0..=nz {
                for i in 0..=nx {
                    let q = p(i, k);
                    let n = Vec3::new(hh(i - 1, k) - hh(i + 1, k), 2.0 * w / nx as f32, hh(i, k - 1) - hh(i, k + 1)).normalize();
                    let off = land.off_path(q);
                    let dirt = ss(0.55, -0.75, off);
                    let (dist, side) = to_line(&land.street, q);
                    let rut = if dist < 2.3 { (1.0 - (side.abs() - 0.85).abs() / 0.42).max(0.0) * (0.4 + 0.6 * noise(Vec3::new(q.x * 0.4, 1.0, q.y * 0.4))) } else { 0.0 };
                    let c = turf(q) * (1.0 - 0.3 * ss(0.0, 1.0, dark(q)));
                    s.v(Vec3::new(q.x, hh(i, k), q.y), n, c, Kind::Ground, 1.0 - 0.55 * dark(q), q, Vec2::new(dirt, rut));
                    if let Some(l) = s.uv1.last_mut() {
                        l[0] = dirt;
                    }
                }
            }
            for k in 0..nz as u32 {
                for i in 0..nx as u32 {
                    let a = k * (nx as u32 + 1) + i;
                    // за краем земли нет: там луг долины
                    if edge(p(i as i32, k as i32)) > 1.02 {
                        continue;
                    }
                    s.quad(a, a + nx as u32 + 1, a + nx as u32 + 2, a + 1);
                }
            }
            if !s.idx.is_empty() {
                out.push(s.build());
            }
        }
    }
    out
}

/// Цвет травы: пятна посветлее и потемнее.
pub fn turf(q: Vec2) -> Vec3 {
    let k = ss(0.32, 0.68, fbm2(q.x * 0.11 + 7.0, q.y * 0.11));
    rgb(0x4a6a28).lerp(rgb(0x8ba43c), k)
}

/// Просёлок поверх луга долины.
pub fn driveway(land: &Land) -> Mesh {
    let mut s = Sculpt::new(77);
    let l = &land.drive;
    let mut pts = vec![];
    for w in l.windows(2) {
        let n = (w[0].distance(w[1]) / 0.8).ceil() as usize;
        pts.extend((0..n).map(|i| w[0].lerp(w[1], i as f32 / n as f32)));
    }
    let across: [(f32, f32); 9] = [(-3.1, -0.06), (-2.4, 0.05), (-1.6, 0.075), (-0.85, 0.04), (0.0, 0.085), (0.85, 0.04), (1.6, 0.075), (2.4, 0.05), (3.1, -0.06)];
    for (i, p) in pts.iter().enumerate() {
        let d = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize_or(Vec2::X);
        let n = Vec2::new(-d.y, d.x);
        for (j, (o, y)) in across.iter().enumerate() {
            let q = *p + n * (*o + (noise(Vec3::new(i as f32 * 0.6, j as f32, 0.0)) - 0.5) * 0.4);
            let dirt = [0.0, 0.25, 0.8, 1.0, 0.55, 1.0, 0.8, 0.25, 0.0][j];
            let rut = if j == 3 || j == 5 { 0.7 } else { 0.0 };
            s.v(Vec3::new(q.x, land.valley(q) + y + 0.03, q.y), Vec3::Y, turf(q), Kind::Ground, 0.95, q, Vec2::new(dirt, rut));
        }
    }
    let w = across.len() as u32;
    for i in 0..pts.len() as u32 - 1 {
        for j in 0..w - 1 {
            let a = i * w + j;
            s.quad(a, a + 1, a + w + 1, a + w);
        }
    }
    s.build()
}

/// Трава и цветы кусками: каждая травинка стоит на своей высоте.
pub fn grass(land: &Land, busy: &dyn Fn(Vec2) -> f32, dark: &dyn Fn(Vec2) -> f32) -> Vec<(Vec3, Mesh)> {
    const SIDE: f32 = 9.0;
    let mut out = vec![];
    let (n, m) = ((HALF.x / SIDE).ceil() as i32, (HALF.y / SIDE).ceil() as i32);
    for tz in -m..m {
        for tx in -n..n {
            let o = Vec2::new(tx as f32, tz as f32) * SIDE;
            let mid = o + Vec2::splat(SIDE / 2.0);
            if edge(mid) > 1.02 {
                continue;
            }
            let c = Vec3::new(mid.x, land.h(mid), mid.y);
            let mut s = Sculpt::new((tz * 131 + tx * 7 + 9000) as u64);
            let mut g = Rng::new((tz * 977 + tx * 31 + 500) as u64);
            // у улицы и домов гуще, в чаще реже
            let near = 1.0 - ss(26.0, 46.0, (mid - Vec2::new(6.0, -8.0)).length());
            let tufts = (SIDE * SIDE * (3.0 + 11.0 * near)) as usize;
            for _ in 0..tufts {
                let q = o + Vec2::new(g.f(), g.f()) * SIDE;
                let off = land.off_path(q);
                let room = busy(q);
                let wild = noise(Vec3::new(q.x * 0.35, 9.0, q.y * 0.35));
                if off < -0.35 + g.f() * 0.5 || room < 0.05 || g.f() > 0.42 + wild * 1.05 || edge(q) > 0.99 {
                    continue;
                }
                let y = land.h(q);
                let tall = (0.10 + 0.30 * wild * wild + 0.10 * g.f()) * (0.45 + 0.55 * ss(0.0, 1.6, off)) * (1.0 + 0.5 * (1.0 - ss(0.0, 0.8, room)));
                let base = turf(q) * (1.0 - 0.35 * dark(q));
                let blades = 5 + g.n(6);
                for _ in 0..blades {
                    let a = g.r(0.0, 6.283);
                    let lean = Vec3::new(a.cos(), 0.0, a.sin());
                    let root = Vec3::new(q.x, y - 0.02, q.y) - c + lean * g.f() * 0.10;
                    let h = tall * g.r(0.6, 1.25);
                    let side = Vec3::new(-lean.z, 0.0, lean.x) * (0.006 + h * 0.024);
                    let bend = lean * h * g.r(0.12, 0.65);
                    let tone = base * g.r(0.75, 1.3);
                    let tip = tone * Vec3::new(1.75, 1.5, 1.05);
                    let nn = (Vec3::Y * 1.0 + lean * 0.45).normalize();
                    let sd = g.f();
                    let ao = 1.0 - 0.4 * dark(q);
                    let mdl = root + Vec3::Y * h * 0.55 + bend * 0.35;
                    let i = [
                        s.v(root - side, nn, tone * 0.45, Kind::Grass, ao * 0.5, Vec2::ZERO, Vec2::new(0.0, sd)),
                        s.v(root + side, nn, tone * 0.45, Kind::Grass, ao * 0.5, Vec2::X, Vec2::new(0.0, sd)),
                        s.v(mdl + side * 0.8, nn, tone, Kind::Grass, ao, Vec2::new(1.0, 0.5), Vec2::new(h * 0.9, sd)),
                        s.v(mdl - side * 0.8, nn, tone, Kind::Grass, ao, Vec2::new(0.0, 0.5), Vec2::new(h * 0.9, sd)),
                        s.v(root + Vec3::Y * h + bend, nn, tip, Kind::Grass, ao, Vec2::Y, Vec2::new(h * 2.4, sd)),
                    ];
                    s.quad(i[0], i[1], i[2], i[3]);
                    s.tri(i[3], i[2], i[4]);
                }
                // цветы полянами
                let bloom = noise(Vec3::new(q.x * 0.23 + 40.0, 2.0, q.y * 0.23));
                if bloom > 0.52 && g.f() < 0.45 * near + 0.08 && off > 0.1 {
                    let c0 = g.pick(&[0xf2e9d0u32, 0xf2d24a, 0xe8b93a, 0xe88fae, 0xa98be0, 0xf2f0ea, 0xd9683f]);
                    let top = Vec3::new(q.x, y + tall * g.r(0.9, 1.4) + 0.05, q.y) - c + g.dir() * 0.05;
                    flower(&mut s, top, g.r(0.022, 0.042), paint(Kind::Grass, c0).color, tall * 1.4);
                }
            }
            // опавшие листья: и на траве, и на дороге
            for _ in 0..(SIDE * SIDE * (0.5 + 2.6 * near)) as usize {
                let q = o + Vec2::new(g.f(), g.f()) * SIDE;
                if edge(q) > 0.97 || noise(Vec3::new(q.x * 0.5, 4.0, q.y * 0.5)) < 0.40 {
                    continue;
                }
                let n = (land.normal(q) + g.dir() * 0.35).normalize();
                let d = n.any_orthonormal_vector();
                let d = Quat::from_axis_angle(n, g.r(0.0, 6.28)) * d;
                let c0 = rgb(g.pick(&[0x8a6a2c, 0xa8842f, 0x7d4f26, 0x6f7a2e, 0xb89a3e]));
                let l = g.r(0.05, 0.11);
                s.leaf(Vec3::new(q.x, land.h(q) + 0.015, q.y) - c, d * l, n.cross(d), l * 0.62, n, c0, Kind::Grass, 1.0 - 0.4 * dark(q), 0.0);
            }
            if !s.idx.is_empty() {
                out.push((c, s.build()));
            }
        }
    }
    out
}

/// Цветок из пяти лепестков.
pub fn flower(s: &mut Sculpt, at: Vec3, r: f32, c: Vec3, sway: f32) {
    let t = s.rng.r(0.0, 6.0);
    let up = (Vec3::Y + s.rng.dir() * 0.5).normalize();
    let x = up.any_orthonormal_vector();
    let z = up.cross(x);
    for i in 0..5 {
        let a = t + i as f32 * 1.2566;
        let d = x * a.cos() + z * a.sin();
        let sd = z * a.cos() - x * a.sin();
        s.leaf(at, (d + up * 0.25) * r, sd, r * 0.95, up, c, Kind::Grass, 1.0, sway);
    }
    s.leaf(at + up * r * 0.12 - x * r * 0.25, x * r * 0.5, z, r * 0.5, up, rgb(0xe0a030), Kind::Grass, 1.0, sway);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Land {
        let q = |x: f32, z: f32| Vec3::new(CENTER.x + x, -42.0 + x * 0.01, CENTER.y + z);
        Land::new(&[[q(-200.0, -200.0), q(200.0, -200.0), q(200.0, 200.0)], [q(-200.0, -200.0), q(200.0, 200.0), q(-200.0, 200.0)]])
    }

    #[test]
    fn meets_the_valley_at_the_rim() {
        let l = plain();
        for i in 0..40 {
            let a = i as f32 * 0.157;
            let p = Vec2::new(a.cos(), a.sin()) * HALF;
            assert!((l.h(p * 0.95) - l.valley(p * 0.95) - 0.07).abs() < 0.01);
            assert!(l.h(p) < l.valley(p) - 0.4, "край уходит под луг");
        }
    }

    #[test]
    fn street_is_easy_to_drive() {
        let l = plain();
        for w in l.street.windows(2) {
            let k = (l.h(w[1]) - l.h(w[0])).abs() / w[0].distance(w[1]);
            assert!(k < 0.14, "уклон {k} у {}", w[0]);
        }
        assert!(l.off_path(l.street[20]) < -2.0);
    }
}
