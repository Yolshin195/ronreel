//! Вещи: колесо со спицами, фонарный столб, забор, колодец, палатка, крытая
//! повозка, костёр, круг для поединков, бочки, каменное колесо на холме.

use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::house::*;
use crate::mesh::{paint, Kind, Paint, Sculpt};
use crate::noise::{noise, rgb, Rng};

/// Колесо со спицами: ось вдоль Z, середина в нуле.
pub fn wheel(s: &mut Sculpt, r: f32, w: f32) {
    let spokes = 12;
    let across = Quat::from_rotation_x(FRAC_PI_2);
    // обод из гнутых косяков, снаружи железная шина
    let rim: Vec<(f32, f32)> = vec![(r * 0.86, -w * 0.5), (r * 0.965, -w * 0.5), (r * 0.965, w * 0.5), (r * 0.86, w * 0.5), (r * 0.86, -w * 0.5)];
    s.lathe(Vec3::ZERO, across, &rim, 36, plank().dim(0.82));
    let t = w * 0.62;
    let tyre: Vec<(f32, f32)> = vec![(r * 0.965, -t * 0.5), (r, -t * 0.42), (r, t * 0.42), (r * 0.965, t * 0.5)];
    s.lathe(Vec3::ZERO, across, &tyre, 36, iron());
    for i in 0..spokes {
        let a = i as f32 / spokes as f32 * TAU;
        let d = Vec3::new(a.cos(), a.sin(), 0.0);
        s.tube(&[d * r * 0.14, d * r * 0.45, d * r * 0.88], &[r * 0.052, r * 0.036, r * 0.045], 7, plank(), false, |_, _| 1.0);
        for z in [-w * 0.5, w * 0.5] {
            s.blob(Vec3::new((a + 0.13).cos() * r * 0.915, (a + 0.13).sin() * r * 0.915, z), Vec3::splat(r * 0.022), 0, 0.0, 1.0, iron(), |_| 1.0, 0.0);
        }
    }
    let hub: Vec<(f32, f32)> = vec![(0.0, -w * 0.95), (r * 0.09, -w * 0.95), (r * 0.13, -w * 0.6), (r * 0.18, -w * 0.4), (r * 0.18, w * 0.4), (r * 0.13, w * 0.6), (r * 0.09, w * 1.05), (0.0, w * 1.05)];
    s.lathe(Vec3::ZERO, across, &hub, 16, oak());
    for z in [-w * 0.55, w * 0.55] {
        s.lathe(Vec3::Z * z, across, &[(r * 0.15, -0.02), (r * 0.165, -0.02), (r * 0.165, 0.02), (r * 0.15, 0.02)], 16, iron());
    }
}

pub fn barrel(s: &mut Sculpt, at: Vec3, r: f32, h: f32) {
    let belly = |t: f32| r * (0.86 + 0.16 * (t * PI).sin());
    let prof: Vec<(f32, f32)> = (0..=8).map(|i| { let t = i as f32 / 8.0; (belly(t), t * h) }).collect();
    s.lathe(at, Quat::IDENTITY, &prof, 20, plank());
    s.lathe(at, Quat::IDENTITY, &[(belly(1.0), h), (belly(1.0) * 0.88, h), (belly(1.0) * 0.88, h - 0.03), (0.0, h - 0.03)], 20, plank().dim(0.8));
    for t in [0.10, 0.30, 0.70, 0.90] {
        s.lathe(at, Quat::IDENTITY, &[(belly(t - 0.03) + 0.008, (t - 0.03) * h), (belly(t + 0.03) + 0.008, (t + 0.03) * h)], 20, iron());
    }
}

pub fn crate_box(s: &mut Sculpt, at: Vec3, k: f32, yaw: f32) {
    s.with(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), |s| {
        for sg in [-1.0f32, 1.0] {
            for i in 0..4 {
                let y = k * (i as f32 + 0.5) / 4.0;
                s.block(Vec3::new(0.0, y, sg * k * 0.5), Vec3::new(k, k * 0.235, 0.025), Quat::IDENTITY, plank());
                s.block(Vec3::new(sg * k * 0.5, y, 0.0), Vec3::new(0.025, k * 0.235, k), Quat::IDENTITY, plank());
            }
            for e in [-1.0f32, 1.0] {
                s.block(Vec3::new(sg * k * 0.47, k * 0.5, e * k * 0.52), Vec3::new(0.06, k * 1.02, 0.04), Quat::IDENTITY, oak());
            }
        }
        s.block(Vec3::new(0.0, k * 0.98, 0.0), Vec3::new(k, 0.03, k), Quat::IDENTITY, plank().dim(0.8));
    });
}

/// Столб с фонарём на крюке. Огонёк — на [`POST_LAMP`].
pub const POST_LAMP: Vec3 = Vec3::new(0.52, 2.28, 0.0);
pub fn lamp_post(seed: u64) -> Mesh {
    let mut s = Sculpt::new(seed);
    let p: Vec<Vec3> = (0..7).map(|i| { let t = i as f32 / 6.0; Vec3::new(0.05 * (t * 5.0 + seed as f32).sin(), t * 2.9 - 0.3, 0.04 * (t * 4.0).cos()) }).collect();
    s.tube(&p, &[0.11, 0.095, 0.09, 0.085, 0.085, 0.08, 0.075], 8, paint(Kind::Bark, 0x7a5a3c), true, |a, _| 1.0 + 0.08 * (a * 3.0).sin());
    let arm: Vec<Vec3> = (0..8).map(|i| { let t = i as f32 / 7.0; Vec3::new(0.05 + 0.48 * t, 2.45 + 0.20 * (t * PI * 0.9).sin(), 0.0) }).collect();
    s.tube(&arm, &[0.045, 0.04, 0.04, 0.035, 0.035, 0.03, 0.03, 0.025], 7, oak(), true, |_, _| 1.0);
    s.beam(Vec3::new(0.06, 1.95, 0.0), Vec3::new(0.34, 2.58, 0.0), 0.05, 0.05, Vec3::Z, oak());
    lantern(&mut s, POST_LAMP, 1.15);
    for i in 0..5 {
        let a = i as f32 * 1.26;
        s.blob(Vec3::new(a.cos() * 0.2, 0.0, a.sin() * 0.2), Vec3::new(0.13, 0.09, 0.12), 1, 0.3, 1.5, paint(Kind::Stone, 0x8c8678), |_| 0.8, 0.0);
    }
    s.build()
}

/// Забор по земле от точки к точке.
pub fn fence(s: &mut Sculpt, line: &[Vec3], high: f32) {
    for w in line.windows(2) {
        let n = (w[0].distance(w[1]) / 1.55).round().max(1.0) as usize;
        for i in 0..n {
            let (a, b) = (w[0].lerp(w[1], i as f32 / n as f32), w[0].lerp(w[1], (i + 1) as f32 / n as f32));
            for (j, q) in [a, b].iter().enumerate() {
                if j == 1 && i + 1 < n {
                    continue;
                }
                let t = Vec3::new(s.rng.s(0.05), high + s.rng.s(0.06), s.rng.s(0.05));
                s.rod(*q - Vec3::Y * 0.3, *q + t, 0.075, 0.06, 8, paint(Kind::Bark, 0x86623f));
            }
            for y in [0.36, 0.78] {
                let j = Vec3::Y * s.rng.s(0.05);
                let e = (b - a).normalize_or(Vec3::X) * 0.12;
                s.beam(a + Vec3::Y * high * y + j - e, b + Vec3::Y * high * y - j + e, 0.10, 0.045, (b - a).cross(Vec3::Y), plank());
            }
        }
    }
}

/// Колодец под крышей.
pub fn well() -> Mesh {
    let mut s = Sculpt::new(44);
    s.lathe(Vec3::ZERO, Quat::IDENTITY, &[(0.98, -0.2), (0.95, 0.78), (0.98, 0.80), (0.98, 0.90), (0.70, 0.90), (0.70, 0.1)], 22, paint(Kind::Masonry, 0x9c9584));
    s.lathe(Vec3::Y * 0.3, Quat::IDENTITY, &[(0.70, 0.0), (0.0, 0.0)], 22, paint(Kind::Cloth, 0x0c1a1c));
    for sg in [-1.0, 1.0] {
        s.beam(Vec3::new(sg * 0.92, 0.0, 0.0), Vec3::new(sg * 0.92, 2.25, 0.0), 0.13, 0.13, Vec3::Z, oak());
        s.beam(Vec3::new(sg * 0.92, 1.8, 0.0), Vec3::new(sg * 0.92, 2.2, 0.45), 0.08, 0.08, Vec3::X, oak());
        s.beam(Vec3::new(sg * 0.92, 1.8, 0.0), Vec3::new(sg * 0.92, 2.2, -0.45), 0.08, 0.08, Vec3::X, oak());
    }
    s.rod(Vec3::new(-1.1, 1.5, 0.0), Vec3::new(1.05, 1.5, 0.0), 0.075, 0.075, 10, plank());
    s.rod(Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.0, 1.5, 0.0), 0.015, 0.015, 5, paint(Kind::Cloth, 0xc2a878));
    s.lathe(Vec3::new(0.0, 0.66, 0.0), Quat::IDENTITY, &[(0.12, 0.0), (0.16, 0.28), (0.14, 0.28)], 12, plank());
    for sg in [-1.0f32, 1.0] {
        shingles(&mut s, 9, 6, paint(Kind::Tile, 0x8a5533).vary(0.3), 0.04, move |u, v| Vec3::new(-sg * (u * 2.0 - 1.0) * 1.35, 2.95 - v * 0.88 + 0.08 * v * v, sg * v * 0.98));
    }
    s.beam(Vec3::new(-1.38, 2.99, 0.0), Vec3::new(1.38, 2.99, 0.0), 0.16, 0.08, Vec3::Y, oak());
    s.build()
}

/// Шатёр с двумя цветами полос.
pub fn tent() -> Mesh {
    let mut s = Sculpt::new(45);
    let n = 10;
    let (r, h, wall) = (2.1, 3.5, 1.45);
    for i in 0..n {
        let open = i == 0;
        let (a0, a1) = (i as f32 / n as f32 * TAU - 0.314, (i + 1) as f32 / n as f32 * TAU - 0.314);
        let c = paint(Kind::Cloth, if i % 2 == 0 { 0xe4d6b6 } else { 0xb98a5a }).vary(0.02);
        let at = move |a: f32, t: f32, q: f32| Vec3::new(a.sin() * q, t, a.cos() * q);
        s.sheet(6, 8, c, 0.0, Vec2::new(1.3, 3.0), move |u, v| {
            let a = a0 + (a1 - a0) * (1.0 - u);
            let sag = 0.13 * (v * PI).sin();
            at(a, h - (h - wall) * v.powf(0.82), r * v - sag)
        });
        if !open {
            s.sheet(6, 4, c.dim(0.92), 0.0, Vec2::new(1.3, 1.5), move |u, v| {
                let a = a0 + (a1 - a0) * (1.0 - u);
                at(a, wall * (1.0 - v), r + 0.05 * (a * 24.0).sin() * v)
            });
        }
        s.sheet(8, 1, paint(Kind::Cloth, 0xa8542e), 0.0, Vec2::ONE, move |u, v| {
            let a = a0 + (a1 - a0) * (1.0 - u);
            at(a, wall + 0.02 - v * (0.16 + 0.10 * (u * PI * 2.0).sin().abs()), r + 0.05)
        });
    }
    s.rod(Vec3::ZERO, Vec3::Y * (h + 0.6), 0.06, 0.04, 8, oak());
    pennant(&mut s, Vec3::Y * (h + 0.55), 0.6, 0xc4482e);
    s.lathe(Vec3::new(0.3, 0.0, 0.2), Quat::IDENTITY, &[(0.55, 0.0), (0.6, 0.12), (0.5, 0.3), (0.0, 0.36)], 14, paint(Kind::Cloth, 0x8a4a3a));
    s.build()
}

fn pennant(s: &mut Sculpt, at: Vec3, l: f32, c: u32) {
    s.sheet(8, 3, paint(Kind::Cloth, c), 0.0, Vec2::new(l, 0.3), move |u, v| at + Vec3::new(u * l, -v * 0.26 * (1.0 - u * 0.95) - 0.1 * u, 0.06 * (u * 7.0).sin()));
}

/// Крытая повозка: дуги, полотно, дышло. Перед — +X.
pub fn wain(seed: u64) -> Mesh {
    let mut s = Sculpt::new(seed);
    let (l, w) = (2.7, 1.35);
    let y = 0.92;
    for i in 0..5 {
        s.block(Vec3::new(0.0, y, (i as f32 - 2.0) * w / 5.0), Vec3::new(l, 0.06, w / 5.1), Quat::IDENTITY, plank());
    }
    for sg in [-1.0f32, 1.0] {
        for i in 0..3 {
            s.beam(Vec3::new(-l / 2.0, y + 0.14 + i as f32 * 0.17, sg * (w / 2.0 + 0.02 * i as f32)), Vec3::new(l / 2.0, y + 0.14 + i as f32 * 0.17, sg * (w / 2.0 + 0.02 * i as f32)), 0.155, 0.04, Vec3::Z, plank());
        }
        for x in [-1.2, 0.0, 1.2] {
            s.beam(Vec3::new(x, y - 0.05, sg * (w / 2.0 + 0.04)), Vec3::new(x, y + 0.6, sg * (w / 2.0 + 0.09)), 0.07, 0.05, Vec3::Z, oak());
        }
        for (x, r) in [(-0.85, 0.62), (0.95, 0.5)] {
            s.with(Transform::from_xyz(x, r, sg * (w / 2.0 + 0.24)), |s| wheel(s, r, 0.09));
        }
    }
    for x in [-0.85, 0.95] {
        s.rod(Vec3::new(x, if x < 0.0 { 0.62 } else { 0.5 }, -0.9), Vec3::new(x, if x < 0.0 { 0.62 } else { 0.5 }, 0.9), 0.05, 0.05, 8, oak());
    }
    let hood = move |u: f32, v: f32| {
        let a = v * PI;
        let x = (u - 0.5) * (l + 0.35);
        let k = 1.0 - 0.05 * (u * PI * 4.0).sin().powi(2) + 0.06 * (u * 2.0 - 1.0).abs().powf(4.0);
        Vec3::new(x + 0.12 * (u * 2.0 - 1.0) * a.sin(), y + 0.55 + a.sin().powf(0.85) * 1.12 * k, a.cos() * (w / 2.0 + 0.08) * k)
    };
    s.sheet(28, 22, paint(Kind::Cloth, 0xe8dcc0).vary(0.0), 0.02, Vec2::new(3.0, 3.6), hood);
    s.beam(Vec3::new(1.35, 0.62, 0.0), Vec3::new(3.1, 0.35, 0.0), 0.09, 0.09, Vec3::Z, oak());
    s.build()
}

/// Костёр: камни, поленья, пламя.
pub fn campfire() -> Mesh {
    let mut s = Sculpt::new(46);
    for i in 0..11 {
        let a = i as f32 / 11.0 * TAU;
        let k = s.rng.r(0.14, 0.22);
        s.blob(Vec3::new(a.cos() * 0.72, 0.05, a.sin() * 0.72), Vec3::new(k * 1.2, k, k), 1, 0.35, 1.4, paint(Kind::Stone, 0x8a8478), |_| 0.8, 0.0);
    }
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.3;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        s.rod(d * 0.52 + Vec3::Y * 0.05, d * -0.04 + Vec3::Y * 0.52, 0.065, 0.05, 8, paint(Kind::Bark, 0x3c2a20));
    }
    flames(&mut s, Vec3::Y * 0.08, 0.34, 1.05, 14);
    s.build()
}

pub fn flames(s: &mut Sculpt, at: Vec3, r: f32, h: f32, n: usize) {
    for i in 0..n {
        let a = i as f32 * 2.4;
        let q = (i as f32 / n as f32).sqrt() * r;
        let (hh, w) = (h * (1.0 - q / r * 0.55) * s.rng.r(0.75, 1.1), r * 0.42);
        let root = at + Vec3::new(a.cos() * q, 0.0, a.sin() * q);
        for (k, c) in [(1.0, rgb(0xff5a14)), (0.68, rgb(0xffa726)), (0.38, rgb(0xffe08a))] {
            let base = s.pos.len() as u32;
            for (t, ww) in [(0.0, 0.6), (0.25, 1.0), (0.6, 0.62), (1.0, 0.0f32)] {
                for j in 0..5 {
                    let b = j as f32 / 5.0 * TAU;
                    let d = Vec3::new(b.cos(), 0.0, b.sin());
                    s.v(root + d * w * ww * k + Vec3::Y * t * hh * k, (d + Vec3::Y * 0.4).normalize(), c, Kind::Fire, 1.0, Vec2::new(0.0, t), Vec2::ZERO);
                }
            }
            for t in 0..3u32 {
                for j in 0..5u32 {
                    let (p, q) = (base + t * 5 + j, base + t * 5 + (j + 1) % 5);
                    s.quad(p, q, q + 5, p + 5);
                }
            }
        }
    }
}

/// Круг для поединков: брёвна по кругу с проходом.
pub fn ring() -> Mesh {
    let mut s = Sculpt::new(47);
    let n = 26;
    let r = 4.1;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        if !(1..n - 1).contains(&i) {
            continue;
        }
        let q = Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let h = s.rng.r(0.62, 0.86);
        s.rod(q - Vec3::Y * 0.3, q + Vec3::Y * h, 0.15, 0.14, 9, paint(Kind::Bark, 0x86623f));
        s.lathe(q + Vec3::Y * (h - 0.002), Quat::IDENTITY, &[(0.135, 0.0), (0.0, 0.012)], 9, paint(Kind::Wood, 0xc79a62));
        if i % 2 == 1 && i < n - 2 {
            let b = (i as f32 + 2.0) / n as f32 * TAU;
            s.rod(q * 1.05 + Vec3::Y * 0.42, Vec3::new(b.cos() * r * 1.05, 0.42, b.sin() * r * 1.05), 0.075, 0.07, 7, paint(Kind::Bark, 0x7a5a3a));
        }
    }
    s.build()
}

/// Бревно-скамья у костра.
pub fn log_seat(s: &mut Sculpt, at: Vec3, yaw: f32) {
    let d = Quat::from_rotation_y(yaw) * Vec3::X * 0.85;
    s.rod(at - d + Vec3::Y * 0.2, at + d + Vec3::Y * 0.2, 0.22, 0.2, 10, paint(Kind::Bark, 0x7a5a3c));
}

/// Телега с сеном.
pub fn hay_cart() -> Mesh {
    let mut s = Sculpt::new(48);
    for i in 0..5 {
        s.block(Vec3::new(0.0, 0.78, (i as f32 - 2.0) * 0.23), Vec3::new(1.9, 0.05, 0.22), Quat::IDENTITY, plank());
    }
    for sg in [-1.0f32, 1.0] {
        for y in [0.92, 1.08] {
            s.beam(Vec3::new(-0.95, y, sg * 0.6), Vec3::new(0.95, y, sg * 0.6), 0.14, 0.04, Vec3::Z, plank());
        }
        for x in [-0.9, 0.0, 0.9] {
            s.beam(Vec3::new(x, 0.7, sg * 0.63), Vec3::new(x, 1.2, sg * 0.66), 0.06, 0.05, Vec3::Z, oak());
        }
        s.with(Transform::from_xyz(-0.1, 0.58, sg * 0.82), |s| wheel(s, 0.58, 0.08));
        s.beam(Vec3::new(0.9, 0.74, sg * 0.42), Vec3::new(2.6, 0.45, sg * 0.36), 0.07, 0.07, Vec3::Z, oak());
    }
    for x in [-0.97f32, 0.97] {
        s.beam(Vec3::new(x, 1.0, -0.6), Vec3::new(x, 1.0, 0.6), 0.3, 0.04, Vec3::X, plank());
    }
    s.blob(Vec3::new(-0.1, 1.08, 0.0), Vec3::new(0.82, 0.48, 0.52), 3, 0.3, 2.4, straw(), |_| 0.9, 0.0);
    let c = rgb(0xd0ab5e);
    for _ in 0..420 {
        let d = s.rng.dir();
        let d = Vec3::new(d.x, d.y.abs(), d.z);
        let p = Vec3::new(-0.1, 1.08, 0.0) + d * Vec3::new(0.84, 0.5, 0.54);
        let l = (d + s.rng.dir() * 0.9).normalize() * s.rng.r(0.1, 0.24);
        let t = s.rng.r(0.6, 1.2);
        s.leaf(p, l, l.any_orthonormal_vector().normalize(), 0.02, (d + Vec3::Y).normalize(), c * t, Kind::Grass, 0.9, 0.0);
    }
    s.build()
}

/// Гирлянда флажков между точками.
pub fn bunting(s: &mut Sculpt, a: Vec3, b: Vec3, sag: f32) {
    let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    let n = (a.distance(b) / 0.5) as usize;
    let p: Vec<Vec3> = (0..=n).map(|i| at(i as f32 / n as f32)).collect();
    s.tube(&p, &vec![0.012; n + 1], 4, paint(Kind::Cloth, 0x6a5136), false, |_, _| 1.0);
    let d = (b - a).with_y(0.0).normalize_or(Vec3::X);
    for (i, q) in p.windows(2).enumerate() {
        let m = (q[0] + q[1]) * 0.5;
        let c = [0xb8432c, 0xd9a441, 0x5f7f4a, 0xe6d8b4, 0x4a6f8a][i % 5];
        s.leaf(m, -Vec3::Y * 0.34, d, 0.3, (d.cross(Vec3::Y) + Vec3::Y * 0.3).normalize(), rgb(c), Kind::Cloth, 1.0, 0.5);
    }
}

/// Гирлянда огоньков.
pub fn fairy_lights(s: &mut Sculpt, a: Vec3, b: Vec3, sag: f32, step: f32) {
    let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
    let n = (a.distance(b) / step).max(2.0) as usize;
    let p: Vec<Vec3> = (0..=n).map(|i| at(i as f32 / n as f32)).collect();
    s.tube(&p, &vec![0.006; n + 1], 4, paint(Kind::Cloth, 0x3a2c20), false, |_, _| 1.0);
    for q in &p[1..n] {
        s.blob(*q - Vec3::Y * 0.035, Vec3::splat(0.026), 1, 0.0, 1.0, Paint { kind: Kind::Glow, color: warm() * 1.8, vary: 0.0 }, |_| 1.0, 0.0);
    }
}

/// Исполинское каменное колесо, наполовину в земле, с обломанным краем.
pub fn old_wheel(r: f32) -> Mesh {
    let mut s = Sculpt::new(49);
    let mut g = Rng::new(49);
    let stone = paint(Kind::Stone, 0x9a9684).vary(0.08);
    let n = 30;
    let broken = |i: i32| (6..=8).contains(&i) || i == 11;
    for i in 0..n {
        if broken(i) {
            continue;
        }
        let a = (i as f32 + 0.5) / n as f32 * TAU;
        let d = Vec3::new(a.cos(), a.sin(), 0.0);
        let w = TAU * r / n as f32;
        let k = if broken(i + 1) || broken(i - 1) { 0.75 } else { 1.0 };
        s.block(d * r + g.dir() * 0.12, Vec3::new(w * 0.99 * k, r * 0.19, r * 0.20), Quat::from_rotation_z(a + FRAC_PI_2 + g.s(0.02)), stone);
        if i % 2 == 0 {
            s.block(d * r * 1.11, Vec3::new(w * 0.62, r * 0.075, r * 0.24), Quat::from_rotation_z(a + FRAC_PI_2), stone.dim(0.92));
        }
    }
    for i in 0..10 {
        if i == 2 {
            continue;
        }
        let a = i as f32 / 10.0 * TAU + 0.16;
        let d = Vec3::new(a.cos(), a.sin(), 0.0);
        let to = if i == 3 { 0.62 } else { 0.93 };
        s.beam(d * r * 0.16, d * r * to, r * 0.085, r * 0.09, Vec3::Z, stone);
    }
    s.lathe(Vec3::Z * -r * 0.11, Quat::from_rotation_x(FRAC_PI_2), &[(0.0, 0.0), (r * 0.17, 0.0), (r * 0.21, r * 0.05), (r * 0.21, r * 0.17), (r * 0.17, r * 0.22), (r * 0.08, r * 0.22), (r * 0.08, r * 0.12), (0.0, r * 0.12)], 26, stone);
    // мох и вьюны свисают с обода
    let (dark, light) = (rgb(0x3a5420), rgb(0x8d9f3e));
    for _ in 0..70 {
        let a = g.r(0.1, PI - 0.1);
        if (1.25..1.95).contains(&a) || (2.25..2.52).contains(&a) {
            continue;
        }
        let q = Vec3::new(a.cos(), a.sin(), 0.0) * r * 1.09 + Vec3::Z * g.s(r * 0.08);
        let k = g.r(0.4, 1.1);
        crate::trees::cap(&mut s, q, Vec3::new(k, k * 0.6, k), 30, 0.42, 0, dark, light, |_| 0.7, 0.2);
    }
    s.build()
}

/// Каменный брод из плит по земле.
pub fn slabs(s: &mut Sculpt, line: &[Vec3], w: f32) {
    let mut g = Rng::new(line.len() as u64 * 31 + 3);
    for p in line.windows(2) {
        let n = (p[0].distance(p[1]) / 0.62).max(1.0) as usize;
        for i in 0..n {
            let q = p[0].lerp(p[1], (i as f32 + 0.5) / n as f32) + Vec3::new(g.s(w), 0.0, g.s(w));
            let r = g.r(0.24, 0.36);
            let y = 0.05 + 0.02 * noise(q);
            s.with(Transform::from_translation(q).with_rotation(Quat::from_rotation_y(g.r(0.0, 6.0))), |s| {
                s.blob(Vec3::ZERO, Vec3::new(r * 1.25, y, r), 2, 0.28, 1.3, paint(Kind::Stone, 0x9c9686), |_| 0.95, 0.0);
            });
        }
    }
}

/// Спящий кот: клубок, хвост, уши, полоски.
pub fn cat(s: &mut Sculpt, at: Vec3, yaw: f32) {
    let fur = paint(Kind::Cloth, 0xa88a66).vary(0.05);
    let dark = paint(Kind::Cloth, 0x5e452f).vary(0.05);
    s.with(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), |s| {
        s.blob(Vec3::new(0.0, 0.10, 0.0), Vec3::new(0.21, 0.115, 0.15), 3, 0.06, 1.5, fur, |d| 0.6 + 0.4 * (d.y + 0.4).clamp(0.0, 1.0), 0.0);
        for i in 0..5 {
            let x = -0.13 + i as f32 * 0.055;
            let k = (1.0 - (x / 0.215f32).powi(2)).sqrt();
            let p: Vec<Vec3> = (0..9).map(|j| { let a = 0.25 + j as f32 / 8.0 * 2.6; Vec3::new(x, 0.10 + a.sin() * 0.118 * k, a.cos() * 0.153 * k) }).collect();
            s.tube(&p, &[0.002, 0.008, 0.011, 0.012, 0.012, 0.012, 0.011, 0.008, 0.002], 5, dark, false, |_, _| 1.0);
        }
        let h = Vec3::new(0.19, 0.095, 0.10);
        s.blob(h, Vec3::new(0.085, 0.07, 0.08), 2, 0.03, 1.0, fur, |_| 0.95, 0.0);
        s.blob(h + Vec3::new(0.055, -0.02, 0.03), Vec3::new(0.035, 0.028, 0.035), 1, 0.0, 1.0, paint(Kind::Cloth, 0xe6d8c0), |_| 1.0, 0.0);
        for sg in [-1.0f32, 1.0] {
            s.lathe(h + Vec3::new(-0.005, 0.045, sg * 0.045), Quat::from_rotation_x(sg * 0.35), &[(0.028, 0.0), (0.0, 0.062)], 5, fur);
        }
        let tail: Vec<Vec3> = (0..9).map(|i| { let a = 2.9 + i as f32 * 0.32; Vec3::new(a.cos() * 0.23, 0.045, -a.sin() * 0.17 + 0.03) }).collect();
        s.tube(&tail, &[0.032, 0.034, 0.034, 0.033, 0.031, 0.03, 0.028, 0.024, 0.012], 7, fur, true, |_, t| 1.0 + 0.08 * (t * 40.0).sin());
    });
}
