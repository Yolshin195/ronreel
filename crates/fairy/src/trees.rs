//! Старые деревья: ствол с досками-корнями, сучья, крона из лиственных шапок.
//! У каждого вида три подробности — вблизи, поодаль и вдали.

use bevy::prelude::*;
use std::f32::consts::TAU;

use crate::mesh::{paint, Kind, Paint, Sculpt};
use crate::noise::{noise, rgb, Rng};

#[derive(Clone, Copy)]
pub struct Sort {
    pub height: f32,
    /// Радиус ствола на высоте груди.
    pub girth: f32,
    /// Где начинается крона, доля высоты.
    pub crown: f32,
    pub spread: f32,
    pub dark: u32,
    pub light: u32,
}

pub const SORTS: &[Sort] = &[
    Sort { height: 23.0, girth: 1.15, crown: 0.36, spread: 8.2, dark: 0x2a4a1c, light: 0x86a83c },
    Sort { height: 26.0, girth: 1.45, crown: 0.40, spread: 9.4, dark: 0x23482a, light: 0x74a040 },
    Sort { height: 20.0, girth: 0.90, crown: 0.34, spread: 7.0, dark: 0x34521e, light: 0x9cb544 },
    Sort { height: 28.0, girth: 1.30, crown: 0.46, spread: 7.8, dark: 0x1f4426, light: 0x6a9a42 },
    Sort { height: 17.0, girth: 0.62, crown: 0.32, spread: 5.6, dark: 0x44561e, light: 0xb4b84a },
];

struct Cap {
    at: Vec3,
    r: f32,
}

/// Скелет дерева один на все подробности.
struct Bones {
    trunk: Vec<Vec3>,
    radii: Vec<f32>,
    limbs: Vec<(Vec<Vec3>, Vec<f32>)>,
    caps: Vec<Cap>,
}

fn bend(from: Vec3, dir: Vec3, len: f32, up: f32, g: &mut Rng) -> Vec<Vec3> {
    let mut d = dir.normalize();
    let mut p = from;
    let mut o = vec![p];
    for _ in 0..5 {
        d = (d + Vec3::Y * up * 0.2 + g.dir() * 0.22).normalize();
        p += d * len / 5.0;
        o.push(p);
    }
    o
}

fn taper(n: usize, a: f32, b: f32) -> Vec<f32> {
    (0..n).map(|i| a + (b - a) * (i as f32 / (n - 1) as f32).powf(0.8)).collect()
}

fn bones(k: &Sort, seed: u64) -> Bones {
    let mut g = Rng::new(seed);
    let n = 13;
    let lean = Vec3::new(g.s(0.05), 0.0, g.s(0.05));
    let trunk: Vec<Vec3> = (0..n).map(|i| {
        let t = i as f32 / (n - 1) as f32;
        let y = k.height * 0.80 * t.powf(1.35);
        Vec3::new(noise(Vec3::new(y * 0.16, seed as f32, 0.0)) - 0.5, 0.0, noise(Vec3::new(y * 0.16, seed as f32, 9.0)) - 0.5) * 1.5 * t.min(0.7) + lean * y + Vec3::Y * (y - 0.35)
    }).collect();
    let radii: Vec<f32> = trunk.iter().map(|p| k.girth * (1.0 - (p.y / k.height / 0.86).max(0.0).powf(1.15) * 0.86).max(0.08)).collect();
    let on = |y: f32| {
        let i = trunk.iter().position(|p| p.y > y).unwrap_or(n - 1).max(1);
        let t = ((y - trunk[i - 1].y) / (trunk[i].y - trunk[i - 1].y)).clamp(0.0, 1.0);
        (trunk[i - 1].lerp(trunk[i], t), radii[i - 1] + (radii[i] - radii[i - 1]) * t)
    };
    let (mut limbs, mut caps) = (vec![], vec![]);
    let count = 8;
    let mut a = g.r(0.0, TAU);
    for i in 0..count {
        let t = i as f32 / (count - 1) as f32;
        let y = k.height * (k.crown + (0.76 - k.crown) * t);
        let (from, r) = on(y);
        a += 2.4 + g.s(0.35);
        let len = k.spread * (1.0 - 0.52 * t) * g.r(0.85, 1.15);
        let dir = Vec3::new(a.cos(), 0.28 + 0.6 * t, a.sin());
        let path = bend(from - Vec3::new(a.cos(), 0.0, a.sin()) * r * 0.4, dir, len, 0.55, &mut g);
        let r0 = (r * 0.58).min(k.girth * 0.42);
        for (at, share) in [(3usize, 0.55), (4, 0.42)] {
            for sg in [-1.0f32, 1.0] {
                let b = a + sg * g.r(0.55, 1.05);
                let twig = bend(path[at], Vec3::new(b.cos(), 0.35, b.sin()), len * share, 0.5, &mut g);
                caps.push(Cap { at: twig[5], r: g.r(1.55, 2.25) * k.spread / 8.0 });
                limbs.push((twig, taper(6, r0 * 0.42, 0.03)));
            }
        }
        caps.push(Cap { at: path[5] + Vec3::Y * 0.4, r: g.r(1.9, 2.6) * k.spread / 8.0 });
        limbs.push((path, taper(6, r0, 0.07)));
    }
    let top = trunk[n - 1];
    for i in 0..9 {
        let b = i as f32 * 2.4;
        let q = (i as f32 / 9.0).sqrt() * k.spread * 0.42;
        caps.push(Cap { at: top + Vec3::new(b.cos() * q, k.height * 0.14 - q * 0.55 + g.s(0.6), b.sin() * q), r: g.r(2.0, 2.8) * k.spread / 8.0 });
    }
    Bones { trunk, radii, limbs, caps }
}

/// Лиственная шапка: тёмная сердцевина и листья по поверхности. Нормали — от
/// середины шапки, поэтому свет ложится крупно, как на рисунке.
#[allow(clippy::too_many_arguments)]
pub fn cap(s: &mut Sculpt, at: Vec3, r: Vec3, leaves: usize, size: f32, detail: u32, dark: Vec3, light: Vec3, lift: impl Fn(Vec3) -> f32, sway: f32) {
    let deep = Paint { kind: Kind::Clump, color: dark.lerp(light, 0.22), vary: 0.1 };
    s.blob(at, r * 0.80, detail, 0.26, 1.9, deep, |d| 0.34 + 0.34 * (d.y * 0.5 + 0.5), sway * 0.5);
    for _ in 0..leaves {
        let d = s.rng.dir();
        let d = Vec3::new(d.x, d.y * 0.9 + 0.12, d.z).normalize();
        let rr = s.rng.r(0.80, 1.06);
        let p = at + d * r * rr;
        // лист торчит наружу и свисает
        let t = s.rng.dir();
        let along = (d * 0.55 + t * 0.75 - Vec3::Y * 0.28).normalize();
        let side = along.cross(d + t * 0.4).normalize_or(Vec3::X);
        let l = lift(p) * (0.35 + 0.65 * (d.y * 0.5 + 0.5));
        let c = dark.lerp(light, (l + s.rng.s(0.18)).clamp(0.0, 1.0));
        let n = (d * 0.8 + along * 0.15 + Vec3::Y * 0.15).normalize();
        let ln = size * s.rng.r(0.7, 1.25);
        s.leaf(p, along * ln, side, ln * 0.62, n, c, Kind::Leaf, 0.45 + 0.55 * l, sway);
    }
}

/// Дерево вида `k`; `lod` 0 — вблизи, 2 — вдали.
pub fn tree(k: &Sort, seed: u64, lod: usize) -> Mesh {
    let b = bones(k, seed);
    let mut s = Sculpt::new(seed * 7 + lod as u64);
    let bark = paint(Kind::Bark, 0x94704e).vary(0.05);
    let ph = seed as f32 * 1.7;
    let g = k.girth;
    // доски-корни: у земли ствол раскрывается лепестками
    let shape = move |a: f32, t: f32| {
        let y = t.powf(1.35);
        let flare = (-y * 17.0).exp();
        let lobes = ((a * 5.0 + ph).sin() * 0.5 + 0.5).powf(1.5) * 0.75 + ((a * 3.0 - ph).sin() * 0.5 + 0.5) * 0.35;
        1.0 + flare * (0.25 + lobes) + 0.06 * (a * 7.0 + ph + t * 9.0).sin() + 0.05 * (a * 4.0 - t * 14.0).sin()
    };
    s.tube(&b.trunk, &b.radii, [26, 12, 7][lod], bark, false, shape);
    if lod < 2 {
        let n = 8;
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + s.rng.s(0.3);
            let len = g * s.rng.r(1.7, 3.6);
            let turn = s.rng.s(0.7);
            let path: Vec<Vec3> = (0..8).map(|j| {
                let t = j as f32 / 7.0;
                let b = a + turn * t * t + 0.16 * (t * 9.0 + ph + i as f32).sin();
                Vec3::new(b.cos(), 0.0, b.sin()) * (g * 0.75 + len * t) + Vec3::Y * (g * 0.52 * (1.0 - t).powf(1.7) - 0.02 - 0.20 * t * t + 0.05 * (t * 11.0).sin() * (1.0 - t))
            }).collect();
            let rr: Vec<f32> = (0..8).map(|j| g * 0.26 * (1.0 - j as f32 / 7.0).powf(0.75) + 0.035).collect();
            s.tube(&path, &rr, [9, 5, 4][lod], bark, false, |_, _| 1.0);
        }
    }
    let sides = [9, 5, 4][lod];
    for (i, (p, r)) in b.limbs.iter().enumerate() {
        if lod == 2 && i % 5 != 4 {
            continue;
        }
        s.tube(p, r, sides, bark.dim(0.9), false, |_, _| 1.0);
    }
    let (dark, light) = (rgb(k.dark), rgb(k.light));
    let (lo, hi) = (k.height * k.crown, k.height);
    let lift = move |p: Vec3| ((p.y - lo) / (hi - lo)).clamp(0.0, 1.0) * 0.62 + 0.30 * (p.with_y(0.0).length() / k.spread).min(1.0) + 0.08;
    let (leaves, size, det) = [(370, 0.37, 2), (105, 0.63, 1), (30, 1.10, 1)][lod];
    for c in &b.caps {
        let r = Vec3::new(c.r, c.r * 0.74, c.r);
        let n = (leaves as f32 * (c.r / 2.0).powi(2)) as usize;
        cap(&mut s, c.at, r, n, size, det, dark, light, lift, 0.7);
    }
    // плющ по стволу
    if lod < 2 && seed % 2 == 1 {
        let n = [900, 220][lod];
        for _ in 0..n {
            let y = s.rng.f().powf(1.6) * k.height * 0.30;
            let a = 1.0 + (y * 0.7 + ph).sin() * 0.8 + s.rng.s(0.9 - y * 0.05);
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let t = ((y + 0.35) / (k.height * 0.8)).powf(1.0 / 1.35);
            let i = ((t * 12.0) as usize).min(11);
            let c = b.trunk[i].lerp(b.trunk[i + 1], t * 12.0 - i as f32);
            let r = b.radii[i] * shape(a, t);
            let side = Vec3::new(-d.z, 0.0, d.x);
            let ln = [0.17, 0.32][lod];
            let tone = dark.lerp(light, s.rng.r(0.15, 0.75));
            let dn = (-Vec3::Y + d * 0.5 + side * s.rng.s(0.8)).normalize();
            s.leaf(c.with_y(y) + d * (r + 0.03), dn * ln, side, ln * 0.85, (d + Vec3::Y * 0.3).normalize(), tone, Kind::Leaf, 0.8, 0.15);
        }
    }
    s.build()
}

/// Куст: несколько шапок у земли.
pub fn bush(seed: u64, lod: usize, bloom: Option<u32>) -> Mesh {
    let mut s = Sculpt::new(seed * 13 + lod as u64);
    let mut g = Rng::new(seed);
    let (dark, light) = (rgb(g.pick(&[0x24401c, 0x2c4a1c, 0x35481a])), rgb(g.pick(&[0x7f9636, 0x94a038, 0x6c8a32])));
    for i in 0..5 {
        let a = i as f32 * 1.35 + g.s(0.4);
        let q = if i == 0 { 0.0 } else { g.r(0.45, 0.85) };
        let r = g.r(0.45, 0.75) * if i == 0 { 1.35 } else { 1.0 };
        let at = Vec3::new(a.cos() * q, r * 0.62, a.sin() * q);
        let (n, size) = [(420, 0.115), (90, 0.24)][lod.min(1)];
        cap(&mut s, at, Vec3::new(r, r * 0.88, r), n, size, 1, dark, light, |p| (p.y / 1.25).clamp(0.0, 1.0), 0.35);
        if let (Some(c), 0) = (bloom, lod) {
            for _ in 0..16 {
                let d = g.dir();
                let d = Vec3::new(d.x, d.y.abs() * 0.8 + 0.1, d.z).normalize();
                crate::land::flower(&mut s, at + d * Vec3::new(r, r * 0.88, r) * 1.04, g.r(0.045, 0.08), rgb(c), 0.35);
            }
        }
    }
    s.build()
}

/// Папоротник: дуги с перьями.
pub fn fern(seed: u64) -> Mesh {
    let mut s = Sculpt::new(seed);
    let mut g = Rng::new(seed * 3);
    let (dark, light) = (rgb(0x2b4a1a), rgb(0x86a03a));
    let n = 11;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + g.s(0.25);
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-d.z, 0.0, d.x);
        let len = g.r(0.55, 0.95);
        let at = |t: f32| d * len * t + Vec3::Y * (len * 0.95 * t * (1.25 - t) + 0.02);
        let m = 13;
        for j in 1..m {
            let t = j as f32 / m as f32;
            let p = at(t);
            let w = (t * (1.08 - t) * 3.2).powf(0.7) * len * 0.30;
            for sg in [-1.0, 1.0] {
                let v = (side * sg + d * 0.5 - Vec3::Y * 0.12).normalize() * w;
                s.leaf(p, v, d, w * 0.34, (Vec3::Y + d * 0.3).normalize(), dark.lerp(light, 0.25 + 0.65 * t), Kind::Leaf, 0.5 + 0.5 * t, 0.2 * t);
            }
        }
    }
    s.build()
}

/// Валун с соседями.
pub fn rock(seed: u64) -> Mesh {
    let mut s = Sculpt::new(seed);
    let mut g = Rng::new(seed * 5 + 1);
    let p = paint(Kind::Stone, 0x8d887c);
    for i in 0..3 {
        let r = if i == 0 { 1.0 } else { g.r(0.25, 0.5) };
        let a = g.r(0.0, TAU);
        let q = if i == 0 { 0.0 } else { 1.0 + r * 0.4 };
        s.with(Transform::from_xyz(a.cos() * q, r * 0.18, a.sin() * q).with_rotation(Quat::from_rotation_y(g.r(0.0, 6.0)) * Quat::from_rotation_z(g.s(0.3))), |s| {
            s.blob(Vec3::ZERO, Vec3::new(r * 1.1, r * 0.66, r * 0.86), 3, 0.42, 1.15, p, |d| 0.55 + 0.45 * (d.y + 0.5).clamp(0.0, 1.0), 0.0);
        });
    }
    s.build()
}

/// Грибы: шляпки с пятнами.
pub fn mushrooms(seed: u64) -> Mesh {
    let mut s = Sculpt::new(seed);
    let mut g = Rng::new(seed * 11);
    for _ in 0..5 {
        let (a, q, h) = (g.r(0.0, TAU), g.r(0.0, 0.24), g.r(0.10, 0.24));
        let at = Vec3::new(a.cos() * q, 0.0, a.sin() * q);
        let r = h * g.r(0.42, 0.62);
        s.lathe(at, Quat::from_rotation_z(g.s(0.2)), &[(r * 0.30, 0.0), (r * 0.22, h * 0.8)], 8, paint(Kind::Plaster, 0xe8dcc0));
        let top: Vec<(f32, f32)> = (0..=6).map(|i| { let t = i as f32 / 6.0 * 1.57; (r * t.cos(), h * 0.78 + r * 0.72 * t.sin()) }).collect();
        s.lathe(at, Quat::IDENTITY, &top, 12, paint(Kind::Cloth, g.pick(&[0xb5381f, 0xc4552a, 0xa8322a])));
        for _ in 0..6 {
            let (b, e) = (g.r(0.0, TAU), g.r(0.3, 1.2));
            let d = Vec3::new(b.cos() * e.cos(), e.sin() * 0.72, b.sin() * e.cos());
            s.blob(at + Vec3::Y * h * 0.78 + d * r, Vec3::splat(r * 0.12), 0, 0.0, 1.0, paint(Kind::Plaster, 0xf4ead2), |_| 1.0, 0.0);
        }
    }
    s.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_trees_are_much_lighter() {
        let n: Vec<usize> = (0..3).map(|l| tree(&SORTS[0], 1, l).indices().unwrap().len() / 3).collect();
        assert!(n[0] < 60_000 && n[1] * 3 < n[0] && n[2] * 2 < n[1], "{n:?}");
    }

    #[test]
    fn same_seed_same_tree() {
        let a = tree(&SORTS[2], 4, 2);
        let b = tree(&SORTS[2], 4, 2);
        assert_eq!(a.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().get_bytes(), b.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().get_bytes());
    }
}
