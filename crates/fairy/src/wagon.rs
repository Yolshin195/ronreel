//! Два паровых дома на колёсах. Перед смотрит на −X, вход — с +Z, ноль — земля
//! под колёсами. Первый: котёл, облучок под навесом, спальня с книгами.
//! Второй: бочка-оранжерея с кухней. Их можно сцепить ([`crate::couple`]).

use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::house::*;
use crate::mesh::{paint, Hole, Kind, Paint, Sculpt};
use crate::noise::{rgb, Rng};
use crate::props::{barrel, cat, crate_box, fairy_lights, flames, wheel};
use crate::trees::cap;

/// Где стоит первый дом (координаты места).
pub const A: Vec3 = Vec3::new(-3.5, 0.0, 1.0);
/// Второй дом: сцеплен и отдельно.
pub const B_NEAR: Vec3 = Vec3::new(4.05, 0.0, 1.0);
pub const B_AWAY: Vec3 = Vec3::new(7.45, 0.0, 1.0);

/// Пол обоих домов.
pub const FLOOR: f32 = 1.15;
/// Полудлина и полуширина кузова.
pub const LONG: f32 = 2.7;
pub const LONG_B: f32 = 2.6;
pub const WIDE: f32 = 1.25;
/// Край задней площадки первого и передней второго.
pub const EDGE_A: f32 = 3.35;
pub const EDGE_B: f32 = -3.2;
/// Проход из дома в дом.
pub const GATE: Hole = Hole { x0: -0.46, x1: 0.46, y0: FLOOR, y1: FLOOR + 2.0, arch: 0.9 };
/// Боковая дверь первого дома.
pub const DOOR: Hole = Hole { x0: 0.08, x1: 1.06, y0: FLOOR, y1: FLOOR + 1.98, arch: 0.92 };
/// Конец рычага сцепки, середина оси.
pub const LEVER: Vec3 = Vec3::new(3.12, FLOOR + 0.12, 1.0);

pub struct Built {
    pub mesh: Mesh,
    pub boxes: Vec<(Vec3, Vec3)>,
    /// Лампы: где, люмены, дальность.
    pub lamps: Vec<(Vec3, f32, f32)>,
    /// Колёса: ось и радиус.
    pub wheels: Vec<(Vec3, f32)>,
    pub smoke: Option<Vec3>,
}

const T: f32 = 0.10;

/// Крыша первого: выгнутый скат с отливом у карниза.
fn roof_a(z: f32) -> f32 {
    let t = (z.abs() / (WIDE + 0.45)).min(1.2);
    FLOOR + 3.55 - 1.62 * t.powf(1.35) + 0.22 * t.powf(7.0)
}

/// Крыша второго: бочка.
fn roof_b(z: f32) -> f32 {
    let t = (z.abs() / (WIDE + 0.12)).min(1.0);
    FLOOR + 1.55 + 1.38 * (1.0 - t.powf(2.4)).max(0.0).powf(0.62)
}

fn boards(s: &mut Sculpt, x0: f32, x1: f32, y0: f32, y1: f32, holes: &[Hole], p: Paint) {
    let n = ((y1 - y0) / 0.15).round() as usize;
    for i in 0..n {
        let y = y0 + (i as f32 + 0.5) * (y1 - y0) / n as f32;
        let mut cuts = vec![x0];
        for h in holes.iter().filter(|h| h.y0 - 0.12 < y && h.y1 > y) {
            cuts.extend([h.x0 - 0.08, h.x1 + 0.08]);
        }
        cuts.push(x1);
        for c in cuts.chunks(2) {
            if c[1] - c[0] > 0.06 {
                s.block(Vec3::new((c[0] + c[1]) * 0.5, y, 0.03), Vec3::new(c[1] - c[0], (y1 - y0) / n as f32 * 0.96, 0.06), Quat::IDENTITY, p);
            }
        }
    }
}

fn chassis(s: &mut Sculpt, x0: f32, x1: f32) {
    for z in [-0.72, 0.72] {
        s.beam(Vec3::new(x0, FLOOR - 0.24, z), Vec3::new(x1, FLOOR - 0.24, z), 0.15, 0.24, Vec3::Y, oak());
    }
    let n = ((x1 - x0) / 0.8) as usize;
    for i in 0..=n {
        let x = x0 + (x1 - x0) * i as f32 / n as f32;
        s.beam(Vec3::new(x, FLOOR - 0.10, -WIDE), Vec3::new(x, FLOOR - 0.10, WIDE), 0.12, 0.09, Vec3::Y, oak());
    }
    for x in [x0, x1] {
        s.block(Vec3::new(x, FLOOR - 0.24, 0.0), Vec3::new(0.06, 0.28, 1.75), Quat::IDENTITY, iron());
    }
}

fn axle(s: &mut Sculpt, x: f32, r: f32, z: f32) {
    let low = (r + 0.10).min(FLOOR - 0.65);
    s.rod(Vec3::new(x, r, -z - 0.05), Vec3::new(x, r, z + 0.05), 0.06, 0.06, 10, iron());
    for sg in [-1.0f32, 1.0] {
        // рессора под осью: выше пол дома
        for i in 0..4 {
            let l = 0.62 - i as f32 * 0.12;
            let y = low + i as f32 * 0.035;
            let p: Vec<Vec3> = (0..7).map(|k| { let t = k as f32 / 3.0 - 1.0; Vec3::new(x + t * l, y + 0.16 * t * t * (l / 0.62), sg * 0.72) }).collect();
            s.tube(&p, &[0.022; 7], 5, iron(), true, |_, _| 1.0);
        }
        s.block(Vec3::new(x, (low + r) * 0.5, sg * 0.72), Vec3::new(0.14, r - low + 0.16, 0.12), Quat::IDENTITY, iron());
    }
}

/// Перила из точёных столбиков от `a` до `b` (y — пол).
fn railing(s: &mut Sculpt, a: Vec3, b: Vec3, h: f32) {
    let n = (a.distance(b) / 0.19).max(1.0).round() as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        if i == 0 || i == n {
            s.beam(p, p + Vec3::Y * (h + 0.07), 0.08, 0.08, Vec3::X, oak());
            s.blob(p + Vec3::Y * (h + 0.11), Vec3::splat(0.052), 1, 0.0, 1.0, plank(), |_| 1.0, 0.0);
        } else {
            s.lathe(p, Quat::IDENTITY, &[(0.022, 0.0), (0.022, h * 0.15), (0.036, h * 0.3), (0.018, h * 0.52), (0.034, h * 0.72), (0.02, h)], 8, plank());
        }
    }
    s.beam(a + Vec3::Y * h, b + Vec3::Y * h, 0.055, 0.09, Vec3::Y, oak());
    s.beam(a + Vec3::Y * 0.06, b + Vec3::Y * 0.06, 0.05, 0.05, Vec3::Y, oak());
}

fn moss(s: &mut Sculpt, at: Vec3, k: f32, seed: u64) {
    let mut g = Rng::new(seed);
    for _ in 0..7 {
        let q = at + Vec3::new(g.s(k * 1.5), g.s(0.02) - 0.02, g.s(k * 0.45));
        let r = k * g.r(0.22, 0.55);
        cap(s, q, Vec3::new(r, r * 0.24, r * 0.7), 60, 0.05, 1, rgb(0x33491c), rgb(0x73893a), |_| 0.6, 0.01);
    }
}

fn herbs(s: &mut Sculpt, at: Vec3, c: u32) {
    s.rod(at, at - Vec3::Y * 0.1, 0.008, 0.008, 4, paint(Kind::Cloth, 0xb89c68));
    for i in 0..34 {
        let a = i as f32 * 2.4;
        let d = Vec3::new(a.cos() * 0.38, -1.0, a.sin().abs() * 0.38).normalize();
        let l = s.rng.r(0.16, 0.34);
        let (j, t) = (s.rng.f(), s.rng.r(0.7, 1.3));
        s.leaf(at - Vec3::Y * (0.08 + 0.05 * j), d * l, Vec3::new(-a.sin(), 0.0, a.cos()), 0.05, (d + Vec3::Z).normalize(), rgb(c) * t, Kind::Leaf, 0.85, 0.12);
    }
}

fn gauge(s: &mut Sculpt, at: Vec3, dir: Vec3, r: f32) {
    let q = Quat::from_rotation_arc(Vec3::Y, dir);
    s.lathe(at, q, &[(r, -0.04), (r * 1.12, -0.02), (r * 1.12, 0.02), (r * 0.94, 0.03)], 16, brass());
    s.lathe(at, q, &[(r * 0.94, 0.018), (0.0, 0.018)], 16, paint(Kind::Plaster, 0xf3ead0));
    let x = dir.any_orthonormal_vector();
    s.beam(at + dir * 0.026 - x * r * 0.2, at + dir * 0.026 + (x * 0.8 + dir.cross(x) * 0.5) * r * 0.75, r * 0.09, 0.006, dir, paint(Kind::Cloth, 0x8a1f14));
}

fn pipe(s: &mut Sculpt, p: &[Vec3], r: f32, c: Paint) {
    // скругляем углы
    let mut o = vec![p[0]];
    for w in p.windows(3) {
        let k = r * 2.6;
        let (a, b) = ((w[0] - w[1]).normalize() * k, (w[2] - w[1]).normalize() * k);
        for i in 0..=5 {
            let t = i as f32 / 5.0;
            o.push(w[1] + a * (1.0 - t) * (1.0 - t) + b * t * t);
        }
    }
    o.push(p[p.len() - 1]);
    s.tube(&o, &vec![r; o.len()], 10, c, true, |_, _| 1.0);
    for e in [(p[0], p[1]), (p[p.len() - 1], p[p.len() - 2])] {
        let d = (e.1 - e.0).normalize();
        s.rod(e.0, e.0 + d * r * 0.8, r * 1.45, r * 1.45, 10, c.dim(0.85));
    }
}

/// Котёл: медный бак в поясах, топка, труба под колпаком.
fn boiler(s: &mut Sculpt, at: Vec3) -> Vec3 {
    let r = 0.50;
    s.lathe(at, Quat::IDENTITY, &[(r * 0.9, 0.0), (r * 1.06, 0.03), (r * 1.06, 0.14), (r, 0.16), (r, 1.62), (r * 0.94, 1.80), (r * 0.74, 1.98), (r * 0.40, 2.08), (r * 0.40, 2.16)], 30, copper());
    for y in [0.46, 0.92, 1.58] {
        s.lathe(at, Quat::IDENTITY, &[(r, y - 0.035), (r + 0.025, y - 0.03), (r + 0.025, y + 0.03), (r, y + 0.035)], 30, copper().dim(0.6));
        for i in 0..18 {
            let a = i as f32 / 18.0 * TAU;
            s.blob(at + Vec3::new(a.cos() * (r + 0.027), y, a.sin() * (r + 0.027)), Vec3::splat(0.014), 0, 0.0, 1.0, brass(), |_| 1.0, 0.0);
        }
    }
    // топка смотрит к вознице и вбок
    let f = at + Vec3::new(-0.12, 0.42, r - 0.02);
    s.block(f + Vec3::Z * 0.03, Vec3::new(0.46, 0.36, 0.10), Quat::IDENTITY, iron());
    s.block(f + Vec3::Z * 0.075, Vec3::new(0.34, 0.24, 0.03), Quat::IDENTITY, Paint { kind: Kind::Glow, color: rgb(0xff7a1c) * 1.7, vary: 0.0 });
    for i in 0..6 {
        s.block(f + Vec3::new(-0.15 + i as f32 * 0.06, 0.0, 0.095), Vec3::new(0.02, 0.26, 0.02), Quat::IDENTITY, iron());
    }
    // труба с коленом
    let t = at + Vec3::Y * 2.14;
    s.tube(&[t, t + Vec3::Y * 0.75, t + Vec3::new(-0.10, 0.98, 0.0), t + Vec3::new(-0.24, 1.22, 0.0), t + Vec3::new(-0.28, 1.45, 0.0), t + Vec3::new(-0.28, 2.02, 0.0)], &[0.17; 6], 16, copper().dim(0.8), true, |_, _| 1.0);
    for (o, d) in [(Vec3::new(0.0, 0.7, 0.0), 0.0), (Vec3::new(-0.28, 1.5, 0.0), 0.0), (Vec3::new(-0.28, 1.98, 0.0), 0.0)] {
        s.lathe(t + o + Vec3::X * d, Quat::IDENTITY, &[(0.17, -0.04), (0.205, -0.03), (0.205, 0.03), (0.17, 0.04)], 16, brass());
    }
    let top = t + Vec3::new(-0.28, 2.02, 0.0);
    for i in 0..4 {
        let a = i as f32 * FRAC_PI_2 + 0.78;
        s.rod(top + Vec3::new(a.cos() * 0.15, 0.0, a.sin() * 0.15), top + Vec3::new(a.cos() * 0.15, 0.20, a.sin() * 0.15), 0.012, 0.012, 5, iron());
    }
    s.lathe(top + Vec3::Y * 0.18, Quat::IDENTITY, &[(0.27, 0.0), (0.25, 0.03), (0.05, 0.19), (0.0, 0.20)], 16, copper());
    gauge(s, at + Vec3::new(-0.33, 1.28, 0.42), Vec3::new(-0.62, 0.0, 0.78), 0.11);
    top + Vec3::Y * 0.2
}

/// Первый дом.
pub fn first() -> Built {
    let mut s = Sculpt::new(71);
    let (l, w) = (LONG, WIDE);
    let mut boxes = vec![];
    chassis(&mut s, -5.5, EDGE_A);
    let wheels = vec![(Vec3::new(-3.05, 0.80, 0.0), 0.80), (Vec3::new(1.95, 1.0, 0.0), 1.0)];
    for (at, r) in &wheels {
        axle(&mut s, at.x, *r, w + 0.2);
    }
    // пол: настил от облучка до задней площадки
    let n = 44;
    for i in 0..n {
        let x = -5.55 + (i as f32 + 0.5) * (EDGE_A + 5.55) / n as f32;
        s.block(Vec3::new(x, FLOOR - 0.03, 0.0), Vec3::new((EDGE_A + 5.55) / n as f32 * 0.97, 0.06, 2.0 * w), Quat::IDENTITY, plank().dim(0.85));
    }
    boxes.push((Vec3::new((EDGE_A - 5.55) / 2.0, FLOOR - 0.12, 0.0), Vec3::new(EDGE_A + 5.55, 0.24, 2.0 * w)));

    // стены
    let inside = paint(Kind::Wood, 0xa87848).vary(0.03);
    let win = Hole::new(-1.42, 0.86, FLOOR + 0.92, FLOOR + 1.92, 0.95);
    let win2 = Hole::new(1.95, 0.72, FLOOR + 0.92, FLOOR + 1.85, 0.95);
    let eave = roof_a(w) + 0.02;
    s.with(Transform::from_xyz(0.0, 0.0, w), |s| {
        let h = [DOOR, win, win2];
        s.wall(-l, l, FLOOR - 0.05, |_| eave, T, &h, lime(), inside);
        boards(s, -l, l, FLOOR - 0.12, FLOOR + 0.62, &[DOOR], plank().dim(0.92));
        s.trim(&DOOR, 0.15, 0.14, 0.05, false, oak());
        for q in [win, win2] {
            window(s, &q, 0.04, true, true, false);
            s.with(Transform::from_xyz(0.0, 0.0, -T - 0.01).with_rotation(Quat::from_rotation_y(PI)), |s| s.trim(&Hole { x0: -q.x1, x1: -q.x0, ..q }, 0.07, 0.05, 0.01, true, oak()));
        }
        for x in [-l + 0.02, -0.62, l - 0.02] {
            s.beam(Vec3::new(x, FLOOR - 0.15, 0.07), Vec3::new(x, eave, 0.07), 0.17, 0.13, Vec3::Z, oak());
        }
        s.beam(Vec3::new(-l, eave - 0.07, 0.07), Vec3::new(l, eave - 0.07, 0.07), 0.17, 0.14, Vec3::Z, oak());
        s.beam(Vec3::new(-l, FLOOR + 0.66, 0.06), Vec3::new(DOOR.x0 - 0.08, FLOOR + 0.66, 0.06), 0.10, 0.13, Vec3::Z, oak());
        s.beam(Vec3::new(DOOR.x1 + 0.08, FLOOR + 0.66, 0.06), Vec3::new(l, FLOOR + 0.66, 0.06), 0.10, 0.13, Vec3::Z, oak());
        for (x, d) in [(-l + 0.1, 0.42), (-0.70, -0.36), (l - 0.1, -0.34)] {
            s.beam(Vec3::new(x, eave - 0.62, 0.05), Vec3::new(x + d, eave - 0.1, 0.05), 0.10, 0.09, Vec3::Z, oak());
        }
        // травы и чеснок сушатся у двери
        herbs(s, Vec3::new(-0.30, FLOOR + 1.75, 0.14), 0x6f8a3a);
        herbs(s, Vec3::new(-0.52, FLOOR + 1.62, 0.14), 0x8a7a3a);
        herbs(s, Vec3::new(1.36, FLOOR + 1.72, 0.14), 0x7a9444);
        for i in 0..5 {
            s.blob(Vec3::new(1.36 + 0.03 * (i as f32 * 2.0).sin(), FLOOR + 1.12 + i as f32 * 0.075, 0.16), Vec3::splat(0.042), 1, 0.1, 2.0, paint(Kind::Plaster, 0xf0e4d2), |_| 0.9, 0.0);
        }
        ivy(s, -l + 0.35, 1.0, 2.6, 0.08, 0);
        s.with(Transform::from_xyz(0.0, FLOOR - 0.1, 0.05), |s| ivy(s, -l + 0.25, 0.75, 2.55, 0.04, 420));
        s.with(Transform::from_xyz(0.0, FLOOR - 0.1, 0.05), |s| ivy(s, l - 0.12, 0.6, 2.4, 0.04, 260));
    });
    boxes.extend([
        (Vec3::new((-l + DOOR.x0) / 2.0, FLOOR + 1.05, w - T / 2.0), Vec3::new(DOOR.x0 + l, 2.2, T)),
        (Vec3::new((l + DOOR.x1) / 2.0, FLOOR + 1.05, w - T / 2.0), Vec3::new(l - DOOR.x1, 2.2, T)),
        (Vec3::new(0.0, FLOOR + 1.05, -w + T / 2.0), Vec3::new(l * 2.0, 2.2, T)),
    ]);
    s.with(Transform::from_xyz(0.0, 0.0, -w).with_rotation(Quat::from_rotation_y(PI)), |s| {
        let h = [Hole::new(-1.5, 0.8, FLOOR + 0.95, FLOOR + 1.85, 0.95), Hole::new(1.55, 0.8, FLOOR + 0.95, FLOOR + 1.85, 0.95)];
        s.wall(-l, l, FLOOR - 0.05, |_| eave, T, &h, lime(), inside);
        boards(s, -l, l, FLOOR - 0.12, FLOOR + 0.62, &[], plank().dim(0.92));
        for q in &h {
            window(s, q, 0.04, true, false, true);
        }
        for x in [-l + 0.02, 0.0, l - 0.02] {
            s.beam(Vec3::new(x, FLOOR - 0.15, 0.07), Vec3::new(x, eave, 0.07), 0.17, 0.13, Vec3::Z, oak());
        }
        s.beam(Vec3::new(-l, FLOOR + 0.66, 0.06), Vec3::new(l, FLOOR + 0.66, 0.06), 0.10, 0.13, Vec3::Z, oak());
    });
    // торцы: спереди окошко, сзади проход
    for (sg, hole) in [(-1.0f32, Hole::new(0.42, 0.6, FLOOR + 1.0, FLOOR + 1.75, 0.95)), (1.0, GATE)] {
        s.with(Transform::from_xyz(sg * l, 0.0, 0.0).with_rotation(Quat::from_rotation_y(sg * FRAC_PI_2)), |s| {
            s.wall(-w, w, FLOOR - 0.05, |z| roof_a(z) - 0.06, T, &[hole], lime(), inside);
            if sg < 0.0 {
                window(s, &hole, 0.04, false, false, false);
                boards(s, -w, w, FLOOR - 0.12, FLOOR + 0.62, &[], plank().dim(0.92));
            } else {
                boards(s, -w, w, FLOOR - 0.12, FLOOR + 0.62, &[hole], plank().dim(0.92));
                s.trim(&hole, 0.13, 0.12, 0.04, false, oak());
            }
            for x in [-w + 0.03, w - 0.03] {
                s.beam(Vec3::new(x, FLOOR - 0.15, 0.06), Vec3::new(x, eave, 0.06), 0.17, 0.13, Vec3::Z, oak());
            }
            s.beam(Vec3::new(-w, eave - 0.05, 0.06), Vec3::new(w, eave - 0.05, 0.06), 0.15, 0.12, Vec3::Z, oak());
            for k in [-0.5f32, 0.5] {
                s.beam(Vec3::new(k * w, eave, 0.05), Vec3::new(k * w * 0.5, roof_a(k * w * 0.5) - 0.12, 0.05), 0.11, 0.09, Vec3::Z, oak());
            }
        });
    }
    boxes.extend([
        (Vec3::new(-l + T / 2.0, FLOOR + 1.4, 0.0), Vec3::new(T, 2.9, w * 2.0)),
        (Vec3::new(l - T / 2.0, FLOOR + 1.05, (w + GATE.x1) / 2.0), Vec3::new(T, 2.2, w - GATE.x1)),
        (Vec3::new(l - T / 2.0, FLOOR + 1.05, -(w + GATE.x1) / 2.0), Vec3::new(T, 2.2, w - GATE.x1)),
        (Vec3::new(0.0, FLOOR + 2.95, 0.0), Vec3::new(l * 2.0, 0.12, w * 2.0)),
    ]);

    // крыша в дранке, доски изнутри, резные доски по торцам
    let lap = l + 0.42;
    let sag = |x: f32| 0.05 * (x / lap).powi(2);
    s.sheet(12, 28, inside.dim(0.85), 0.05, Vec2::new(5.6, 4.0), move |u, v| { let z = (v * 2.0 - 1.0) * (w + 0.42); let x = -(u * 2.0 - 1.0) * lap; Vec3::new(x, roof_a(z) + sag(x) - 0.11, z) });
    for sg in [-1.0f32, 1.0] {
        shingles(&mut s, 24, 12, paint(Kind::Tile, 0xbd6e40).vary(0.32), 0.045, move |u, v| { let z = v * (w + 0.47); let x = -sg * (u * 2.0 - 1.0) * lap; Vec3::new(x, roof_a(z) + sag(x) + 0.02, sg * z) });
        let p: Vec<Vec3> = (0..=16).map(|i| { let z = (i as f32 / 8.0 - 1.0) * (w + 0.46); Vec3::new(sg * (lap + 0.02), roof_a(z) + sag(lap) - 0.07, z) }).collect();
        for q in p.windows(2) {
            s.beam(q[0], q[1], 0.06, 0.20, Vec3::Y, oak());
        }
    }
    for i in 0..14 {
        let x = (i as f32 + 0.5) / 7.0 * lap - lap;
        s.block(Vec3::new(x, roof_a(0.0) + sag(x) + 0.07, 0.0), Vec3::new(lap / 7.0 * 1.1, 0.07, 0.30), Quat::from_rotation_z(s.rng.clone().s(0.03)), paint(Kind::Tile, 0x96552f));
    }
    moss(&mut s, Vec3::new(-2.2, roof_a(1.3) + 0.06, 1.42), 0.62, 1);
    moss(&mut s, Vec3::new(-0.6, roof_a(1.5) + 0.05, 1.55), 0.42, 2);
    moss(&mut s, Vec3::new(2.0, roof_a(1.2) + 0.06, 1.35), 0.62, 3);
    moss(&mut s, Vec3::new(1.4, roof_a(0.2) + 0.08, 0.1), 0.42, 4);
    moss(&mut s, Vec3::new(-2.5, roof_a(0.3) + 0.08, 0.2), 0.42, 5);

    // слуховое окно на скате
    let (dx, dz, dy) = (-1.25, 0.72, roof_a(0.72));
    s.with(Transform::from_xyz(dx, dy - 0.15, dz + 0.36), |s| {
        let h = Hole::new(0.0, 0.46, 0.22, 0.88, 1.0);
        s.wall(-0.42, 0.42, -0.1, |x| 1.12 - x.abs() * 0.75, 0.08, &[h], lime(), inside);
        window(s, &h, 0.03, true, false, false);
        for sg in [-1.0f32, 1.0] {
            s.beam(Vec3::new(sg * 0.40, -0.1, 0.03), Vec3::new(sg * 0.40, 0.82, 0.03), 0.09, 0.09, Vec3::Z, oak());
            s.beam(Vec3::new(sg * 0.60, 0.70, 0.16), Vec3::new(0.0, 1.17, 0.16), 0.12, 0.06, Vec3::Z, oak());
            s.with(Transform::from_xyz(sg * 0.42, 0.0, -0.45).with_rotation(Quat::from_rotation_y(sg * FRAC_PI_2)), |s| s.wall(-0.45, 0.45, 0.0, |_| 0.80, 0.06, &[], lime(), inside));
            shingles(s, 5, 4, paint(Kind::Tile, 0xb86a3e).vary(0.3), 0.035, move |u, v| Vec3::new(sg * v * 0.62, 1.22 - v * 0.50, -0.42 + sg * (u - 0.5) * 1.25));
        }
    });

    // площадка на крыше с поклажей и лесенкой
    let ry = roof_a(0.0) + 0.42;
    let (x0, x1, rz) = (0.45, 2.55, 0.62);
    for i in 0..8 {
        s.block(Vec3::new((x0 + x1) / 2.0, ry, (i as f32 - 3.5) * rz * 2.0 / 8.0), Vec3::new(x1 - x0, 0.045, rz * 2.0 / 8.3), Quat::IDENTITY, plank());
    }
    for x in [x0, x1] {
        for z in [-rz, rz] {
            s.beam(Vec3::new(x, roof_a(z) - 0.1, z), Vec3::new(x, ry + 0.52, z), 0.08, 0.08, Vec3::X, oak());
            s.blob(Vec3::new(x, ry + 0.56, z), Vec3::splat(0.05), 1, 0.0, 1.0, plank(), |_| 1.0, 0.0);
        }
    }
    for (a, b) in [((x0, -rz), (x1, -rz)), ((x0, rz), (x1, rz)), ((x0, -rz), (x0, rz)), ((x1, -rz), (x1, rz))] {
        for y in [0.22, 0.44] {
            let p: Vec<Vec3> = (0..9).map(|i| { let t = i as f32 / 8.0; Vec3::new(a.0 + (b.0 - a.0) * t, ry + y - 0.05 * (t * PI).sin(), a.1 + (b.1 - a.1) * t) }).collect();
            s.tube(&p, &[0.018; 9], 6, paint(Kind::Cloth, 0xb39a68), false, |_, t| 1.0 + 0.12 * (t * 160.0).sin());
        }
    }
    for (z, y, r) in [(-0.22, 0.18, 0.17), (0.18, 0.18, 0.17), (-0.02, 0.45, 0.15)] {
        s.rod(Vec3::new(1.55, ry + y, z), Vec3::new(2.42, ry + y, z), r, r, 14, paint(Kind::Cloth, 0xdccfae));
        for x in [1.75, 2.2] {
            s.lathe(Vec3::new(x, ry + y, z), Quat::from_rotation_z(FRAC_PI_2), &[(r + 0.008, -0.02), (r + 0.012, 0.0), (r + 0.008, 0.02)], 14, paint(Kind::Cloth, 0x6f4a2a));
        }
    }
    // корзина
    s.lathe(Vec3::new(1.0, ry + 0.02, 0.0), Quat::IDENTITY, &[(0.30, 0.0), (0.38, 0.40), (0.41, 0.42), (0.38, 0.45), (0.33, 0.43), (0.28, 0.05)], 20, paint(Kind::Thatch, 0xb0803c));
    for i in 0..5 {
        s.blob(Vec3::new(1.0 + 0.16 * (i as f32 * 2.1).cos(), ry + 0.44, 0.16 * (i as f32 * 2.1).sin()), Vec3::splat(0.11), 1, 0.1, 1.5, paint(Kind::Cloth, [0xc8543a, 0xd9b26a, 0x7a9a4a, 0xe4d6b8, 0x8a5a3a][i]), |_| 0.9, 0.0);
    }
    for z in [0.0, 0.34] {
        let q = Vec3::new(1.95 + z, 0.0, 0.0);
        s.beam(q + Vec3::new(0.0, ry + 0.35, rz + 0.02), q + Vec3::new(0.0, roof_a(w + 0.3) + 0.06, w + 0.40), 0.05, 0.06, Vec3::Z, plank());
    }
    for i in 0..6 {
        let t = (i as f32 + 0.6) / 6.4;
        let a = Vec3::new(1.95, ry + 0.35, rz + 0.02).lerp(Vec3::new(1.95, roof_a(w + 0.3) + 0.06, w + 0.40), t);
        s.rod(a, a + Vec3::X * 0.34, 0.02, 0.02, 6, plank());
    }
    vane(&mut s, Vec3::new(2.62, roof_a(0.0) + 0.1, 0.0));

    // облучок: резной передок, диван, навес на столбах
    front(&mut s);
    let smoke = boiler(&mut s, Vec3::new(-3.28, FLOOR, 0.34));
    let cu = copper();
    pipe(&mut s, &[Vec3::new(-2.95, FLOOR + 1.35, 0.62), Vec3::new(-2.58, FLOOR + 1.35, 0.95), Vec3::new(-2.58, FLOOR + 1.35, w + 0.12), Vec3::new(-2.58, FLOOR + 0.75, w + 0.12), Vec3::new(-2.95, FLOOR + 0.75, 0.72)], 0.055, brass());
    pipe(&mut s, &[Vec3::new(-3.28, FLOOR + 1.75, 0.70), Vec3::new(-3.28, FLOOR + 1.75, w + 0.02), Vec3::new(-3.28, FLOOR + 0.2, w + 0.02), Vec3::new(-3.28, FLOOR - 0.3, w - 0.2), Vec3::new(-1.2, FLOOR - 0.42, w - 0.2)], 0.05, cu);
    gauge(&mut s, Vec3::new(-2.58, FLOOR + 1.62, w + 0.13), Vec3::Z, 0.09);
    // ящик с дровами
    s.with(Transform::from_xyz(-3.98, FLOOR, 0.86), |s| {
        for z in [-0.26, 0.26] {
            s.block(Vec3::new(0.0, 0.20, z), Vec3::new(0.62, 0.38, 0.035), Quat::IDENTITY, plank());
        }
        for x in [-0.30, 0.30] {
            s.block(Vec3::new(x, 0.20, 0.0), Vec3::new(0.035, 0.38, 0.52), Quat::IDENTITY, plank());
        }
        for i in 0..7 {
            let (y, z) = (0.36 + (i / 4) as f32 * 0.11, -0.18 + (i % 4) as f32 * 0.12 + (i / 4) as f32 * 0.06);
            s.rod(Vec3::new(-0.27, y, z), Vec3::new(0.27, y, z), 0.058, 0.055, 8, paint(Kind::Bark, 0x7d5a3a));
            s.rod(Vec3::new(-0.272, y, z), Vec3::new(-0.262, y, z), 0.05, 0.05, 8, paint(Kind::Wood, 0xd0a46a));
        }
    });
    barrel(&mut s, Vec3::new(-4.35, FLOOR, 0.45), 0.24, 0.62);

    // порог, лесенка у двери и кот
    let (sx, sz) = (DOOR.mid(), w + 0.20);
    s.block(Vec3::new(sx, FLOOR - 0.035, w - 0.02), Vec3::new(DOOR.width() + 0.1, 0.09, 0.2), Quat::IDENTITY, oak());
    for i in 0..4 {
        let (y, z) = (FLOOR - 0.24 - i as f32 * 0.25, sz + 0.12 + i as f32 * 0.33);
        s.block(Vec3::new(sx, y, z), Vec3::new(1.05, 0.055, 0.34), Quat::IDENTITY, plank());
        boxes.push((Vec3::new(sx, y - 0.05, z), Vec3::new(1.05, 0.16, 0.36)));
    }
    for sg in [-1.0, 1.0] {
        s.beam(Vec3::new(sx + sg * 0.55, FLOOR - 0.06, sz - 0.06), Vec3::new(sx + sg * 0.55, 0.0, sz + 1.36), 0.06, 0.24, Vec3::Z, oak());
    }
    cat(&mut s, Vec3::new(sx + 0.12, FLOOR - 0.24 - 0.25 + 0.03, sz + 0.12 + 0.33), 0.35);

    // задняя площадка
    for z in [-1.0f32, 1.0] {
        railing(&mut s, Vec3::new(l + 0.08, FLOOR, z * (w - 0.08)), Vec3::new(EDGE_A - 0.06, FLOOR, z * (w - 0.08)), 0.85);
        railing(&mut s, Vec3::new(EDGE_A - 0.06, FLOOR, z * (w - 0.08)), Vec3::new(EDGE_A - 0.06, FLOOR, z * 0.66), 0.85);
        boxes.push((Vec3::new((l + EDGE_A) / 2.0, FLOOR + 0.5, z * (w - 0.08)), Vec3::new(EDGE_A - l, 1.0, 0.08)));
        boxes.push((Vec3::new(EDGE_A - 0.06, FLOOR + 0.5, z * 0.92), Vec3::new(0.08, 1.0, 0.55)));
    }
    // под днищем: бак, ящик, крюк
    s.rod(Vec3::new(-1.35, 0.62, 0.72), Vec3::new(0.0, 0.62, 0.72), 0.24, 0.24, 18, copper().dim(0.75));
    for x in [-1.1, -0.25] {
        s.lathe(Vec3::new(x, 0.62, 0.72), Quat::from_rotation_z(FRAC_PI_2), &[(0.245, -0.03), (0.262, 0.0), (0.245, 0.03)], 18, iron());
    }
    crate_box(&mut s, Vec3::new(2.95, 0.42, 0.6), 0.42, 0.0);
    s.rod(Vec3::new(EDGE_A - 0.1, FLOOR - 0.28, 0.0), Vec3::new(EDGE_A + 0.22, FLOOR - 0.28, 0.0), 0.05, 0.045, 10, iron());
    s.lathe(Vec3::new(EDGE_A + 0.2, FLOOR - 0.28, 0.0), Quat::IDENTITY, &[(0.07, -0.05), (0.11, -0.05), (0.11, 0.05), (0.07, 0.05)], 14, iron());

    let mut lamps = vec![(Vec3::new(-0.2, FLOOR + 1.95, 0.0), 9_000.0, 5.0), (Vec3::new(1.6, FLOOR + 0.55, -0.55), 5_000.0, 3.2)];
    for q in [Vec3::new(-5.42, FLOOR + 1.62, 1.18), Vec3::new(-4.22, FLOOR + 1.62, 1.22), Vec3::new(3.05, FLOOR + 1.85, 1.42)] {
        lantern(&mut s, q, 0.95);
        s.rod(q + Vec3::Y * 0.26, q + Vec3::Y * 0.46, 0.008, 0.008, 4, iron());
        lamps.push((q, 3_500.0, 5.0));
    }
    s.beam(Vec3::new(3.05, FLOOR + 2.32, w - 0.05), Vec3::new(3.05, FLOOR + 2.32, 1.48), 0.04, 0.04, Vec3::Y, iron());
    s.beam(Vec3::new(l + 0.0, FLOOR + 1.98, w - 0.05), Vec3::new(3.05, FLOOR + 2.32, w - 0.05), 0.04, 0.04, Vec3::Y, iron());
    inside_first(&mut s, &mut boxes);
    Built { mesh: s.build(), boxes, lamps, wheels, smoke: Some(smoke) }
}

fn vane(s: &mut Sculpt, at: Vec3) {
    let c = copper().dim(0.8);
    s.rod(at, at + Vec3::Y * 1.35, 0.022, 0.014, 8, iron());
    let m = at + Vec3::Y * 0.92;
    for d in [Vec3::X, Vec3::Z] {
        s.rod(m - d * 0.32, m + d * 0.32, 0.011, 0.011, 6, iron());
        for sg in [-1.0, 1.0] {
            s.lathe(m + d * sg * 0.32, Quat::from_rotation_arc(Vec3::Y, d * sg), &[(0.045, 0.0), (0.0, 0.10)], 6, c);
        }
    }
    // петух
    let b = at + Vec3::Y * 1.46;
    s.blob(b, Vec3::new(0.16, 0.10, 0.045), 2, 0.0, 1.0, c, |_| 1.0, 0.0);
    s.beam(b + Vec3::new(-0.10, 0.04, 0.0), b + Vec3::new(-0.17, 0.20, 0.0), 0.075, 0.04, Vec3::Z, c);
    s.blob(b + Vec3::new(-0.18, 0.22, 0.0), Vec3::new(0.05, 0.05, 0.035), 1, 0.0, 1.0, c, |_| 1.0, 0.0);
    s.lathe(b + Vec3::new(-0.22, 0.215, 0.0), Quat::from_rotation_z(FRAC_PI_2), &[(0.018, 0.0), (0.0, 0.06)], 5, brass());
    for i in 0..3 {
        s.blob(b + Vec3::new(-0.21 + i as f32 * 0.03, 0.275, 0.0), Vec3::splat(0.02), 0, 0.0, 1.0, paint(Kind::Metal, 0xb03a24), |_| 1.0, 0.0);
    }
    for i in 0..5 {
        let a = 0.35 + i as f32 * 0.28;
        let p: Vec<Vec3> = (0..6).map(|k| { let t = k as f32 / 5.0; b + Vec3::new(0.10 + 0.26 * t * a.cos() + 0.06 * t * t, 0.03 + 0.30 * t * a.sin() - 0.10 * t * t, 0.0) }).collect();
        s.tube(&p, &[0.02, 0.024, 0.022, 0.02, 0.015, 0.004], 5, c, true, |_, _| 1.0);
    }
}

/// Облучок первого дома.
fn front(s: &mut Sculpt) {
    let w = WIDE - 0.08;
    // передок: гнутые доски с завитками
    for sg in [-1.0f32, 1.0] {
        let z = sg * w;
        let p: Vec<Vec3> = (0..12).map(|i| { let t = i as f32 / 11.0; Vec3::new(-4.35 - 1.32 * t, FLOOR + 0.42 + 0.42 * (t * 1.9).sin().max(0.0) + 0.22 * t * t, z) }).collect();
        for q in p.windows(2) {
            s.beam(q[0], q[1], 0.08, 0.10, Vec3::Z, oak());
        }
        for i in 0..7 {
            let t = (i as f32 + 0.5) / 7.0;
            let q = p[(t * 11.0) as usize];
            s.block(Vec3::new(q.x, (FLOOR + q.y) / 2.0, z), Vec3::new(0.185, q.y - FLOOR, 0.05), Quat::IDENTITY, plank());
        }
        for (cx, cy, r) in [(-4.95, 0.42, 0.20), (-5.32, 0.55, 0.15), (-4.62, 0.24, 0.12)] {
            let q: Vec<Vec3> = (0..22).map(|i| { let t = i as f32 / 21.0; let a = t * TAU * 1.4; Vec3::new(cx + a.cos() * r * (1.0 - 0.75 * t), FLOOR + cy + a.sin() * r * (1.0 - 0.75 * t), z + sg * 0.045) }).collect();
            s.tube(&q, &(0..22).map(|i| 0.024 - 0.0006 * i as f32).collect::<Vec<_>>(), 6, oak(), true, |_, _| 1.0);
        }
    }
    for i in 0..5 {
        s.beam(Vec3::new(-5.60 - 0.012 * i as f32, FLOOR + 0.10 + i as f32 * 0.2, -w), Vec3::new(-5.60 - 0.012 * i as f32, FLOOR + 0.10 + i as f32 * 0.2, w), 0.19, 0.05, Vec3::X, plank());
    }
    s.beam(Vec3::new(-5.68, FLOOR + 1.08, -w - 0.06), Vec3::new(-5.68, FLOOR + 1.08, w + 0.06), 0.10, 0.12, Vec3::Y, oak());
    // диван в стёганой коже
    let hide = paint(Kind::Cloth, 0x7c3a26).vary(0.04);
    s.block(Vec3::new(-4.62, FLOOR + 0.22, -0.15), Vec3::new(0.60, 0.40, 1.75), Quat::IDENTITY, oak());
    for i in 0..6 {
        let z = -0.90 + i as f32 * 0.30;
        s.blob(Vec3::new(-4.62, FLOOR + 0.50, z), Vec3::new(0.33, 0.11, 0.165), 2, 0.0, 1.0, hide, |d| 0.7 + 0.3 * d.y.max(0.0), 0.0);
        s.blob(Vec3::new(-4.35, FLOOR + 0.86, z), Vec3::new(0.10, 0.36, 0.165), 2, 0.0, 1.0, hide, |d| 0.75 - 0.25 * d.x, 0.0);
        s.blob(Vec3::new(-4.455, FLOOR + 0.90, z), Vec3::splat(0.018), 0, 0.0, 1.0, brass(), |_| 1.0, 0.0);
    }
    s.beam(Vec3::new(-4.30, FLOOR + 1.22, -1.08), Vec3::new(-4.30, FLOOR + 1.22, 0.78), 0.09, 0.08, Vec3::X, oak());
    // рычаги и штурвал
    for (z, h, a) in [(0.55, 0.95, 0.12), (0.72, 0.88, -0.10), (0.88, 0.98, 0.18)] {
        let q = Vec3::new(-5.18, FLOOR, z);
        let top = q + Vec3::new(f32::sin(a) * h, h, 0.0);
        s.rod(q, top, 0.018, 0.015, 7, iron());
        s.blob(top, Vec3::splat(0.045), 1, 0.0, 1.0, brass(), |_| 1.0, 0.0);
    }
    s.rod(Vec3::new(-5.42, FLOOR + 0.1, -0.35), Vec3::new(-5.12, FLOOR + 0.95, -0.35), 0.03, 0.03, 8, iron());
    let q = Quat::from_rotation_z(0.36);
    let hub = Vec3::new(-5.12, FLOOR + 0.95, -0.35);
    let ring: Vec<Vec3> = (0..=20).map(|i| { let a = i as f32 / 20.0 * TAU; hub + q * Vec3::new(a.cos() * 0.24, 0.0, a.sin() * 0.24) }).collect();
    s.tube(&ring, &[0.022; 21], 7, plank(), false, |_, _| 1.0);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        s.rod(hub, hub + q * Vec3::new(a.cos() * 0.24, 0.0, a.sin() * 0.24), 0.014, 0.014, 6, brass());
    }
    // навес: столбы, гнутая кровелька в дранке и мху
    let top = |z: f32| FLOOR + 2.30 - 0.34 * (z / 1.35).abs().powf(1.8);
    for x in [-5.45, -4.18] {
        for z in [-w + 0.03, w - 0.03] {
            s.beam(Vec3::new(x, FLOOR, z), Vec3::new(x, top(z) - 0.08, z), 0.09, 0.09, Vec3::X, oak());
            s.beam(Vec3::new(x, top(z) - 0.50, z), Vec3::new(x + if x < -5.0 { 0.34 } else { -0.34 }, top(z) - 0.10, z), 0.06, 0.06, Vec3::Z, oak());
        }
        s.beam(Vec3::new(x, top(1.17) - 0.05, -w), Vec3::new(x, top(1.17) - 0.05, w), 0.09, 0.09, Vec3::Y, oak());
    }
    s.sheet(4, 14, plank().dim(0.7), 0.05, Vec2::new(1.8, 2.8), move |u, v| { let z = (v * 2.0 - 1.0) * 1.42; Vec3::new(-4.82 - (u * 2.0 - 1.0) * 0.92, top(z) - 0.01, z) });
    for sg in [-1.0f32, 1.0] {
        shingles(s, 9, 7, paint(Kind::Tile, 0xbd6e40).vary(0.32), 0.04, move |u, v| { let z = v * 1.46; Vec3::new(-4.82 - sg * (u * 2.0 - 1.0) * 0.95, top(z) + 0.03, sg * z) });
    }
    moss(s, Vec3::new(-4.9, top(1.25) + 0.06, 1.25), 0.45, 11);
    moss(s, Vec3::new(-4.6, top(0.1) + 0.08, 0.0), 0.40, 12);
    // подножка
    s.beam(Vec3::new(-4.7, FLOOR - 0.1, w), Vec3::new(-4.7, 0.42, w + 0.20), 0.05, 0.05, Vec3::X, iron());
    s.beam(Vec3::new(-4.3, FLOOR - 0.1, w), Vec3::new(-4.3, 0.42, w + 0.20), 0.05, 0.05, Vec3::X, iron());
    s.block(Vec3::new(-4.5, 0.42, w + 0.24), Vec3::new(0.55, 0.05, 0.26), Quat::IDENTITY, plank());
}

fn books(s: &mut Sculpt, a: Vec3, l: f32, along: Vec3, face: Vec3) {
    let mut g = Rng::new((a.x * 91.0 + a.y * 57.0 + a.z * 13.0).abs() as u64 + 3);
    let mut t = 0.02;
    while t < l - 0.05 {
        let w = g.r(0.025, 0.055);
        let h = g.r(0.15, 0.225);
        let c = g.pick(&[0x7a2f24u32, 0x2f4a3a, 0x3a4666, 0x8a6a34, 0x5a3a52, 0xa8894a, 0x44342a, 0x7a4a2a]);
        let size = (along * w).abs() + Vec3::Y * h + (face * 0.15).abs();
        s.block(a + along * (t + w / 2.0) + Vec3::Y * h / 2.0, size, Quat::from_axis_angle(face, g.s(0.04)), paint(Kind::Cloth, c));
        t += w + 0.004;
    }
}

fn shelf(s: &mut Sculpt, a: Vec3, l: f32, along: Vec3, face: Vec3, rows: usize) {
    let mid = a + along * l / 2.0;
    let deep = 0.22;
    let h = rows as f32 * 0.30;
    for i in 0..=rows {
        s.block(mid + Vec3::Y * i as f32 * 0.30, (along * l).abs() + (face * deep).abs() + Vec3::Y * 0.028, Quat::IDENTITY, plank());
        if i < rows {
            books(s, a + Vec3::Y * (i as f32 * 0.30 + 0.015), l, along, face);
        }
    }
    for k in [0.0, l] {
        s.block(a + along * k + Vec3::Y * h / 2.0, (along * 0.03).abs() + (face * deep).abs() + Vec3::Y * h, Quat::IDENTITY, oak());
    }
}

fn rug(s: &mut Sculpt, at: Vec3, size: Vec2, c: [u32; 3]) {
    for (i, k) in [1.0f32, 0.86, 0.66, 0.36].iter().enumerate() {
        s.block(at + Vec3::Y * (0.006 + i as f32 * 0.004), Vec3::new(size.x * k, 0.012, size.y * (k - 0.1 * i as f32 * 0.3)), Quat::IDENTITY, paint(Kind::Cloth, c[i % 3]).vary(0.0));
    }
    for sg in [-1.0f32, 1.0] {
        for i in 0..24 {
            let z = (i as f32 / 23.0 - 0.5) * size.y;
            s.rod(at + Vec3::new(sg * size.x / 2.0, 0.008, z), at + Vec3::new(sg * (size.x / 2.0 + 0.06), 0.004, z), 0.006, 0.004, 4, paint(Kind::Cloth, 0xe0d0a8));
        }
    }
}

/// Спальня первого дома: кровать, книги, печка, стол у окна.
fn inside_first(s: &mut Sculpt, boxes: &mut Vec<(Vec3, Vec3)>) {
    s.shade = 0.75;
    let y = FLOOR;
    // кровать под северным окном
    let (bx, bz) = (-1.62, -0.72);
    s.block(Vec3::new(bx, y + 0.20, bz), Vec3::new(1.95, 0.34, 0.86), Quat::IDENTITY, oak());
    s.block(Vec3::new(bx, y + 0.42, bz), Vec3::new(1.90, 0.16, 0.82), Quat::IDENTITY, paint(Kind::Cloth, 0xefe4cc));
    // лоскутное одеяло
    let quilt = [0xb5482f, 0xd9a24a, 0x6f8a4a, 0xe6d5ae, 0x7d4a3a, 0x4f6f7a];
    for i in 0..8 {
        for k in 0..5 {
            let q = Vec3::new(bx - 0.36 + i as f32 * 0.165, y + 0.525 + 0.012 * ((i * k) as f32).sin(), bz - 0.33 + k as f32 * 0.168);
            s.blob(q, Vec3::new(0.10, 0.035, 0.10), 1, 0.0, 1.0, paint(Kind::Cloth, quilt[(i * 2 + k * 3 + i * k) % 6]), |_| 0.95, 0.0);
        }
    }
    for i in 0..8 {
        s.block(Vec3::new(bx - 0.36 + i as f32 * 0.165, y + 0.36, bz + 0.44), Vec3::new(0.16, 0.26, 0.03), Quat::IDENTITY, paint(Kind::Cloth, quilt[(i * 5 + 1) % 6]));
    }
    for z in [-0.19, 0.19] {
        s.blob(Vec3::new(bx - 0.74, y + 0.60, bz + z), Vec3::new(0.17, 0.10, 0.20), 2, 0.06, 1.6, paint(Kind::Cloth, 0xf6efdf), |_| 1.0, 0.0);
    }
    s.block(Vec3::new(bx - 0.98, y + 0.55, bz), Vec3::new(0.06, 0.95, 0.88), Quat::IDENTITY, plank());
    s.block(Vec3::new(bx + 0.98, y + 0.36, bz), Vec3::new(0.06, 0.55, 0.88), Quat::IDENTITY, plank());
    boxes.push((Vec3::new(bx, y + 0.28, bz), Vec3::new(2.0, 0.5, 0.88)));
    // книги над кроватью и у входа
    shelf(s, Vec3::new(-0.50, y + 1.30, -WIDE + T + 0.12), 0.95, Vec3::X, Vec3::Z, 3);
    shelf(s, Vec3::new(LONG - T - 0.13, y + 0.02, 0.56), 0.54, Vec3::Z, Vec3::NEG_X, 6);
    boxes.push((Vec3::new(LONG - T - 0.13, y + 0.9, 0.83), Vec3::new(0.24, 1.8, 0.56)));
    // печка с огнём
    let p = Vec3::new(1.62, y, -0.86);
    let st = paint(Kind::Masonry, 0xa39a88);
    s.block(p + Vec3::new(0.0, 0.10, 0.0), Vec3::new(0.95, 0.20, 0.52), Quat::IDENTITY, st);
    for x in [-0.36, 0.36] {
        s.block(p + Vec3::new(x, 0.50, 0.0), Vec3::new(0.23, 0.62, 0.48), Quat::IDENTITY, st);
    }
    s.block(p + Vec3::new(0.0, 0.92, 0.0), Vec3::new(0.95, 0.24, 0.48), Quat::IDENTITY, st);
    s.block(p + Vec3::new(0.0, 1.07, 0.04), Vec3::new(1.08, 0.08, 0.58), Quat::IDENTITY, oak());
    s.block(p + Vec3::new(0.0, 0.5, -0.18), Vec3::new(0.52, 0.62, 0.05), Quat::IDENTITY, paint(Kind::Stone, 0x2a221d));
    s.block(p + Vec3::new(0.0, 1.75, -0.04), Vec3::new(0.56, 1.30, 0.34), Quat::IDENTITY, st);
    flames(s, p + Vec3::new(0.0, 0.22, 0.02), 0.15, 0.36, 7);
    for (z, a) in [(0.0, 0.25f32), (0.06, -0.3)] {
        s.with(Transform::from_translation(p + Vec3::new(0.0, 0.25, z)).with_rotation(Quat::from_rotation_y(a)), |s| s.rod(Vec3::X * -0.2, Vec3::X * 0.2, 0.04, 0.04, 7, paint(Kind::Bark, 0x3a2a20)));
    }
    boxes.push((p + Vec3::Y * 0.6, Vec3::new(0.98, 1.2, 0.54)));
    // на полке: часы, свеча, чайник
    s.blob(p + Vec3::new(-0.3, 1.20, 0.08), Vec3::new(0.10, 0.09, 0.09), 2, 0.0, 1.0, copper(), |_| 1.0, 0.0);
    gauge(s, p + Vec3::new(0.05, 1.24, 0.12), Vec3::Z, 0.10);
    s.rod(p + Vec3::new(0.34, 1.11, 0.1), p + Vec3::new(0.34, 1.25, 0.1), 0.02, 0.02, 7, paint(Kind::Plaster, 0xf4ead0));
    s.blob(p + Vec3::new(0.34, 1.29, 0.1), Vec3::new(0.012, 0.03, 0.012), 1, 0.0, 1.0, Paint { kind: Kind::Glow, color: rgb(0xffc860) * 2.2, vary: 0.0 }, |_| 1.0, 0.0);
    // стол у южного окна
    let t = Vec3::new(-1.72, y, 0.83);
    s.block(t + Vec3::Y * 0.74, Vec3::new(1.0, 0.05, 0.56), Quat::IDENTITY, plank());
    for x in [-0.42, 0.42] {
        s.beam(t + Vec3::new(x, 0.0, -0.2), t + Vec3::new(x, 0.72, -0.2), 0.06, 0.06, Vec3::X, oak());
    }
    books(s, t + Vec3::new(-0.45, 0.77, 0.14), 0.32, Vec3::X, Vec3::NEG_Z);
    s.block(t + Vec3::new(0.10, 0.775, -0.04), Vec3::new(0.34, 0.012, 0.24), Quat::from_rotation_y(0.2), paint(Kind::Plaster, 0xefe2c0));
    s.lathe(t + Vec3::new(0.38, 0.77, 0.05), Quat::IDENTITY, &[(0.035, 0.0), (0.05, 0.09), (0.042, 0.09), (0.03, 0.01)], 12, paint(Kind::Plaster, 0xb4633a));
    boxes.push((t + Vec3::Y * 0.4, Vec3::new(1.0, 0.78, 0.56)));
    s.rod(Vec3::new(-1.62, y, 0.28), Vec3::new(-1.62, y + 0.42, 0.28), 0.12, 0.17, 12, plank());
    rug(s, Vec3::new(0.62, y, -0.02), Vec2::new(1.5, 1.0), [0x8a2f24, 0xd9b26a, 0x3f5a4a]);
    fairy_lights(s, Vec3::new(-LONG + 0.2, y + 2.25, 0.95), Vec3::new(LONG - 0.2, y + 2.25, 0.95), 0.10, 0.28);
    fairy_lights(s, Vec3::new(-LONG + 0.2, y + 2.25, -0.95), Vec3::new(LONG - 0.2, y + 2.25, -0.95), 0.10, 0.28);
    lantern(s, Vec3::new(-0.2, y + 2.15, 0.0), 0.9);
    s.rod(Vec3::new(-0.2, y + 2.38, 0.0), Vec3::new(-0.2, y + 3.4, 0.0), 0.01, 0.01, 4, iron());
    for x in [-1.8, 0.0, 1.8] {
        s.beam(Vec3::new(x, y + 2.42, -WIDE + 0.08), Vec3::new(x, y + 2.42, WIDE - 0.08), 0.10, 0.12, Vec3::Y, oak());
    }
    for (x, c) in [(1.8, 0x7a9444), (1.8, 0x9a7a4a)] {
        herbs(s, Vec3::new(x, y + 2.36, if c == 0x7a9444 { -0.55 } else { 0.45 }), c);
    }
}

/// Второй дом: бочка с оранжереей.
pub fn second() -> Built {
    let mut s = Sculpt::new(72);
    let (l, w) = (LONG_B, WIDE);
    let mut boxes = vec![];
    chassis(&mut s, EDGE_B, l + 0.25);
    let wheels = vec![(Vec3::new(-1.75, 0.92, 0.0), 0.92), (Vec3::new(1.75, 0.92, 0.0), 0.92)];
    for (at, r) in &wheels {
        axle(&mut s, at.x, *r, w + 0.2);
    }
    let n = 30;
    for i in 0..n {
        let x = EDGE_B + (i as f32 + 0.5) * (l + 0.1 - EDGE_B) / n as f32;
        s.block(Vec3::new(x, FLOOR - 0.03, 0.0), Vec3::new((l + 0.1 - EDGE_B) / n as f32 * 0.97, 0.06, 2.0 * w), Quat::IDENTITY, plank().dim(0.85));
    }
    boxes.push((Vec3::new((l + EDGE_B) / 2.0, FLOOR - 0.12, 0.0), Vec3::new(l - EDGE_B, 0.24, 2.0 * w)));
    let inside = paint(Kind::Wood, 0xb08250).vary(0.03);
    let side = paint(Kind::Wood, 0x8a5a34);
    let eave = roof_b(w - 0.02) + 0.05;
    // бока: доски, круглые окна, стеклянный выступ
    let round = |x: f32, r: f32| Hole { x0: x - r, x1: x + r, y0: FLOOR + 1.32 - r, y1: FLOOR + 1.32 + r, arch: 1.0 };
    let bay = Hole::new(0.35, 1.7, FLOOR + 0.80, FLOOR + 1.62, 0.0);
    for sg in [1.0f32, -1.0] {
        s.with(Transform::from_xyz(0.0, 0.0, sg * w).with_rotation(Quat::from_rotation_y(if sg > 0.0 { 0.0 } else { PI })), |s| {
            let port = round(-1.78, 0.36);
            let port2 = round(2.02, 0.32);
            let mut holes = vec![port, port2];
            if sg > 0.0 {
                holes.push(bay);
            }
            s.wall(-l, l, FLOOR - 0.05, |_| eave, T, &holes, side, inside);
            boards(s, -l, l, FLOOR - 0.12, FLOOR + 0.70, &[], plank().dim(0.85));
            for q in [port, port2] {
                porthole(s, &q, 0.05);
            }
            for x in [-l + 0.02, -1.18, 1.42, l - 0.02] {
                s.beam(Vec3::new(x, FLOOR - 0.15, 0.07), Vec3::new(x, eave + 0.1, 0.07), 0.15, 0.13, Vec3::Z, oak());
            }
            s.beam(Vec3::new(-l, FLOOR + 0.74, 0.06), Vec3::new(l, FLOOR + 0.74, 0.06), 0.09, 0.13, Vec3::Z, oak());
            if sg > 0.0 {
                greenhouse(s, &bay);
            }
        });
        boxes.push((Vec3::new(0.0, FLOOR + 1.05, sg * (w - T / 2.0)), Vec3::new(l * 2.0, 2.2, T)));
    }
    for (sg, hole) in [(-1.0f32, GATE), (1.0, Hole { x0: -0.55, x1: 0.55, y0: FLOOR + 0.92, y1: FLOOR + 2.02, arch: 1.0 })] {
        s.with(Transform::from_xyz(sg * l, 0.0, 0.0).with_rotation(Quat::from_rotation_y(sg * FRAC_PI_2)), |s| {
            s.wall(-w, w, FLOOR - 0.05, |z| roof_b(z) - 0.04, T, &[hole], side, inside);
            boards(s, -w, w, FLOOR - 0.12, FLOOR + 0.62, &[hole], plank().dim(0.85));
            if sg < 0.0 {
                s.trim(&hole, 0.13, 0.12, 0.04, false, oak());
            } else {
                s.glass(&hole, -0.04, true, warm() * 0.95);
                s.trim(&hole, 0.10, 0.10, 0.03, true, oak());
                s.with(Transform::from_xyz(0.0, 0.0, -T - 0.01).with_rotation(Quat::from_rotation_y(PI)), |s| {
                    s.glass(&hole, -0.03, true, warm() * 0.95);
                    s.trim(&hole, 0.08, 0.06, 0.01, true, oak());
                });
                flower_box(s, Vec3::new(0.0, hole.y0 - 0.2, 0.2), 1.4);
            }
            for x in [-w + 0.03, w - 0.03] {
                s.beam(Vec3::new(x, FLOOR - 0.15, 0.06), Vec3::new(x, eave, 0.06), 0.17, 0.13, Vec3::Z, oak());
            }
            // обод бочки по щипцу
            let p: Vec<Vec3> = (0..=18).map(|i| { let z = -(i as f32 / 18.0 * PI).cos() * (w + 0.06); Vec3::new(z, roof_b(z) + 0.01, 0.05) }).collect();
            for q in p.windows(2) {
                s.beam(q[0], q[1], 0.14, 0.16, Vec3::Z, oak());
            }
        });
    }
    boxes.extend([
        (Vec3::new(l - T / 2.0, FLOOR + 1.4, 0.0), Vec3::new(T, 2.9, w * 2.0)),
        (Vec3::new(-l + T / 2.0, FLOOR + 1.05, (w + GATE.x1) / 2.0), Vec3::new(T, 2.2, w - GATE.x1)),
        (Vec3::new(-l + T / 2.0, FLOOR + 1.05, -(w + GATE.x1) / 2.0), Vec3::new(T, 2.2, w - GATE.x1)),
        (Vec3::new(0.0, FLOOR + 2.62, 0.0), Vec3::new(l * 2.0, 0.12, w * 1.6)),
    ]);
    // бочка: клёпки вдоль и железные обручи
    let lap = l + 0.34;
    let arc = move |v: f32| { let z = -(v * PI).cos() * (w + 0.12); Vec3::new(0.0, roof_b(z) + 0.02, z) };
    s.sheet(6, 30, inside.dim(0.9), 0.05, Vec2::new(5.8, 4.2), move |u, v| arc(v) - Vec3::new((u * 2.0 - 1.0) * lap, 0.02, 0.0));
    let staves = 19;
    for i in 0..staves {
        let (a, b) = (arc(i as f32 / staves as f32), arc((i + 1) as f32 / staves as f32));
        let m = (a + b) * 0.5;
        let up = Vec3::new(0.0, b.z - a.z, a.y - b.y).normalize_or(Vec3::Y);
        let (g, e) = (s.rng.s(0.05), s.rng.s(0.04));
        s.beam(m + up * 0.05 - Vec3::X * (lap + g), m + up * 0.05 + Vec3::X * (lap + e), a.distance(b) * 0.985, 0.06, up, side.vary(0.22));
    }
    for x in [-lap + 0.12, -1.45, 0.0, 1.45, lap - 0.12] {
        let p: Vec<Vec3> = (0..=22).map(|i| { let q = arc(i as f32 / 22.0); q + (q - Vec3::new(0.0, FLOOR + 1.2, 0.0)).with_x(0.0).normalize() * 0.095 + Vec3::X * x }).collect();
        for q in p.windows(2) {
            s.beam(q[0], q[1], 0.13, 0.025, (q[0] - Vec3::new(x, FLOOR + 1.2, 0.0)).normalize(), iron());
        }
        for q in p.iter().step_by(3) {
            s.blob(*q + (*q - Vec3::new(x, FLOOR + 1.2, 0.0)).normalize() * 0.015, Vec3::splat(0.02), 0, 0.0, 1.0, iron(), |_| 1.0, 0.0);
        }
    }
    // сад на крыше
    let mut g = Rng::new(720);
    for i in 0..30 {
        let x = -2.35 + (i % 10) as f32 * 0.30 + g.s(0.1);
        let v = 0.50 + (i / 10) as f32 * 0.085 + g.s(0.03);
        let q = arc(v) + Vec3::new(x, 0.09, 0.0);
        let r = g.r(0.16, 0.32);
        cap(&mut s, q, Vec3::new(r, r * 0.42, r), 46, 0.10, 1, rgb(0x3b551c), rgb(0x93a63e), |_| 0.65, 0.03);
        if i % 3 == 0 {
            for _ in 0..4 {
                let d = Vec3::new(g.s(1.0), 1.0, g.s(1.0)).normalize();
                crate::land::flower(&mut s, q + d * r * 0.55, 0.045, rgb(g.pick(&[0xf0ebe0u32, 0xe8718f, 0xf2c23e, 0x9a7ae0])), 0.05);
            }
        }
    }
    for i in 0..46 {
        // свисающие плети разной длины
        let x = -2.5 + g.f() * 2.7;
        let q = arc(0.74 + 0.10 * g.f()) + Vec3::new(x, 0.09, 0.03);
        for j in 0..2 + (g.f() * g.f() * 9.0) as usize {
            let p = q + Vec3::new(0.05 * ((i * 3 + j) as f32 * 0.9).sin(), -0.075 * j as f32, 0.05 + 0.02 * j as f32);
            let a = g.s(0.8);
            s.leaf(p, Vec3::new(a.sin(), -1.0, 0.3).normalize() * g.r(0.06, 0.11), Vec3::X, 0.07, Vec3::new(0.0, 0.4, 1.0).normalize(), rgb(0x4c6b2a) * g.r(0.6, 1.4), Kind::Leaf, 0.8, 0.08);
        }
    }
    // труба, скамья на крыше с подзорной трубой
    let t = arc(0.36) + Vec3::X * 1.95;
    s.tube(&[t, t + Vec3::Y * 0.9, t + Vec3::Y * 1.05], &[0.11, 0.10, 0.10], 12, iron(), true, |_, _| 1.0);
    s.lathe(t + Vec3::Y * 1.12, Quat::IDENTITY, &[(0.19, 0.0), (0.17, 0.03), (0.0, 0.14)], 12, iron());
    // площадка спереди: перила, ступени
    for z in [-1.0f32, 1.0] {
        if z < 0.0 {
            railing(&mut s, Vec3::new(-l - 0.08, FLOOR, z * (w - 0.08)), Vec3::new(EDGE_B + 0.06, FLOOR, z * (w - 0.08)), 0.85);
            boxes.push((Vec3::new((-l + EDGE_B) / 2.0, FLOOR + 0.5, z * (w - 0.08)), Vec3::new(0.6, 1.0, 0.08)));
        }
        railing(&mut s, Vec3::new(EDGE_B + 0.06, FLOOR, z * (w - 0.08)), Vec3::new(EDGE_B + 0.06, FLOOR, z * 0.66), 0.85);
        boxes.push((Vec3::new(EDGE_B + 0.06, FLOOR + 0.5, z * 0.92), Vec3::new(0.08, 1.0, 0.55)));
    }
    for i in 0..4 {
        let (y, z) = (FLOOR - 0.24 - i as f32 * 0.25, w + 0.18 + i as f32 * 0.30);
        s.block(Vec3::new(-l - 0.32, y, z), Vec3::new(0.56, 0.05, 0.30), Quat::IDENTITY, plank());
        boxes.push((Vec3::new(-l - 0.32, y - 0.05, z), Vec3::new(0.56, 0.16, 0.32)));
    }
    for x in [-l - 0.61, -l - 0.03] {
        s.beam(Vec3::new(x, FLOOR - 0.06, w), Vec3::new(x, 0.0, w + 1.22), 0.05, 0.2, Vec3::Z, oak());
    }
    s.rod(Vec3::new(EDGE_B + 0.1, FLOOR - 0.28, 0.0), Vec3::new(EDGE_B - 0.62, FLOOR - 0.28, 0.0), 0.05, 0.045, 10, iron());
    // под днищем: медный бак, дрова, ведро
    s.rod(Vec3::new(-0.85, 0.60, 0.80), Vec3::new(0.75, 0.60, 0.80), 0.27, 0.27, 20, copper());
    for x in [-0.55, 0.45] {
        s.lathe(Vec3::new(x, 0.60, 0.80), Quat::from_rotation_z(FRAC_PI_2), &[(0.275, -0.03), (0.295, 0.0), (0.275, 0.03)], 20, iron());
    }
    barrel(&mut s, Vec3::new(l + 0.02, 0.86, 0.62), 0.0, 0.0);
    s.block(Vec3::new(l + 0.28, FLOOR - 0.12, 0.0), Vec3::new(0.46, 0.06, 1.5), Quat::IDENTITY, plank());
    barrel(&mut s, Vec3::new(l + 0.30, FLOOR - 0.09, 0.45), 0.21, 0.55);
    for i in 0..9 {
        let (r, y) = (0.07, FLOOR - 0.02 + (i / 3) as f32 * 0.13);
        s.rod(Vec3::new(l + 0.12, y, -0.62 + (i % 3) as f32 * 0.15), Vec3::new(l + 0.50, y, -0.62 + (i % 3) as f32 * 0.15), r, r, 8, paint(Kind::Bark, 0x7d5a3a));
    }
    let mut lamps = vec![(Vec3::new(-0.6, FLOOR + 1.9, 0.0), 9_000.0, 5.0), (Vec3::new(1.4, FLOOR + 1.6, 0.2), 6_000.0, 4.0)];
    for q in [Vec3::new(-l - 0.30, FLOOR + 1.80, w + 0.12), Vec3::new(l + 0.30, FLOOR + 1.80, w - 0.05)] {
        lantern(&mut s, q, 0.95);
        s.beam(q + Vec3::new(0.0, 0.28, 0.0), Vec3::new(q.x.signum() * l, q.y + 0.42, w - 0.1), 0.035, 0.035, Vec3::Y, iron());
        lamps.push((q, 3_000.0, 5.0));
    }
    inside_second(&mut s, &mut boxes);
    Built { mesh: s.build(), boxes, lamps, wheels, smoke: None }
}

fn porthole(s: &mut Sculpt, h: &Hole, z: f32) {
    let (r, m) = (h.width() / 2.0, Vec3::new(h.mid(), h.y1 - h.width() / 2.0, 0.0));
    s.block(m - Vec3::Z * 0.03, Vec3::new(h.width() * 1.02, h.width() * 1.02, 0.01), Quat::IDENTITY, oak());
    let full = Hole { x0: h.x0, x1: h.x1, y0: m.y, y1: h.y1, arch: 1.0 };
    for rot in [0.0, PI] {
        s.with(Transform::from_translation(m + Vec3::Z * z).with_rotation(Quat::from_rotation_z(rot)), |s| {
            s.glass(&Hole { x0: -r, x1: r, y0: 0.0, y1: full.y1 - full.y0, arch: 1.0 }, -0.03, true, warm());
        });
        s.with(Transform::from_translation(m - Vec3::Z * (T + 0.012)).with_rotation(Quat::from_rotation_z(rot)), |s| {
            s.glass(&Hole { x0: -r, x1: r, y0: 0.0, y1: full.y1 - full.y0, arch: 1.0 }, 0.0, true, warm() * 0.8);
        });
    }
    let q = Quat::from_rotation_x(FRAC_PI_2);
    s.lathe(m + Vec3::Z * z, q, &[(r * 0.94, -0.03), (r * 0.94, 0.04), (r * 1.08, 0.05), (r * 1.18, 0.02), (r * 1.18, -0.03)], 28, brass());
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        s.blob(m + Vec3::new(a.cos() * r * 1.08, a.sin() * r * 1.08, z + 0.05), Vec3::splat(0.018), 0, 0.0, 1.0, brass(), |_| 1.0, 0.0);
    }
    s.lathe(m - Vec3::Z * (T + 0.01), q, &[(r * 1.16, 0.0), (r * 1.16, -0.05), (r * 0.96, -0.05), (r * 0.96, 0.0)], 28, oak());
}

/// Стеклянный выступ с рассадой.
fn greenhouse(s: &mut Sculpt, h: &Hole) {
    let (d, m) = (0.52, h.mid());
    let g = paint(Kind::Wood, 0x5f7a5a).vary(0.05);
    s.block(Vec3::new(m, h.y0 - 0.03, d / 2.0), Vec3::new(h.width() + 0.14, 0.09, d + 0.1), Quat::IDENTITY, g);
    let n = 5;
    for i in 0..=n {
        let x = h.x0 + h.width() * i as f32 / n as f32;
        let (a, b, c) = (Vec3::new(x, h.y0, d), Vec3::new(x, h.y0 + 0.62, d), Vec3::new(x, h.y1 + 0.14, 0.04));
        s.beam(a, b, 0.035, 0.035, Vec3::Z, g);
        s.beam(b, c, 0.035, 0.035, Vec3::Z, g);
    }
    for (y, z) in [(h.y0 + 0.02, d), (h.y0 + 0.32, d), (h.y0 + 0.62, d)] {
        s.beam(Vec3::new(h.x0, y, z), Vec3::new(h.x1, y, z), 0.035, 0.035, Vec3::Z, g);
    }
    for sg in [0.0f32, 1.0] {
        let x = h.x0 + h.width() * sg;
        s.beam(Vec3::new(x, h.y0 + 0.62, 0.0), Vec3::new(x, h.y0 + 0.62, d), 0.03, 0.03, Vec3::Y, g);
    }
    for x in [h.x0 + 0.2, h.x1 - 0.2] {
        s.beam(Vec3::new(x, h.y0 - 0.55, 0.05), Vec3::new(x, h.y0 - 0.08, d - 0.05), 0.06, 0.06, Vec3::X, oak());
    }
    // горшки в два ряда: видны снаружи и изнутри
    let mut r = Rng::new(733);
    for i in 0..8 {
        let q = Vec3::new(h.x0 + 0.13 + i as f32 * (h.width() - 0.26) / 7.0, h.y0 + 0.02, if i % 2 == 0 { d - 0.15 } else { d - 0.34 });
        s.lathe(q, Quat::IDENTITY, &[(0.055, 0.0), (0.082, 0.13), (0.09, 0.13), (0.09, 0.16), (0.07, 0.16), (0.0, 0.14)], 12, paint(Kind::Plaster, 0xb0603a));
        let k = r.r(0.10, 0.17);
        cap(s, q + Vec3::Y * (0.18 + k * 0.7), Vec3::new(k, k * 1.25, k * 0.9), 60, 0.10, 0, rgb(0x2f5a20), rgb(0x9abf45), |_| 0.7, 0.02);
        for _ in 0..3 {
            let d = r.dir();
            s.blob(q + Vec3::Y * (0.2 + k * 0.7) + d * k, Vec3::splat(0.024), 1, 0.0, 1.0, paint(Kind::Cloth, r.pick(&[0xd8432a, 0xf0b030, 0xe8718f])), |_| 1.0, 0.0);
        }
    }
    s.block(Vec3::new(m, h.y0 + 0.60, d * 0.35), Vec3::new(h.width() - 0.1, 0.02, 0.02), Quat::IDENTITY, Paint { kind: Kind::Glow, color: warm() * 0.9, vary: 0.0 });
}

/// Кухня второго дома.
fn inside_second(s: &mut Sculpt, boxes: &mut Vec<(Vec3, Vec3)>) {
    s.shade = 0.75;
    let y = FLOOR;
    let (x0, x1, z) = (-1.45, 1.35, -0.84);
    // шкафчики, столешница
    s.block(Vec3::new((x0 + x1) / 2.0, y + 0.42, z), Vec3::new(x1 - x0, 0.80, 0.54), Quat::IDENTITY, paint(Kind::Wood, 0x5f7f78));
    for i in 0..5 {
        let x = x0 + (i as f32 + 0.5) * (x1 - x0) / 5.0;
        s.block(Vec3::new(x, y + 0.42, z + 0.28), Vec3::new((x1 - x0) / 5.0 * 0.86, 0.62, 0.03), Quat::IDENTITY, paint(Kind::Wood, 0x6f9088));
        s.blob(Vec3::new(x + 0.17, y + 0.55, z + 0.31), Vec3::splat(0.02), 1, 0.0, 1.0, brass(), |_| 1.0, 0.0);
    }
    s.block(Vec3::new((x0 + x1) / 2.0, y + 0.85, z + 0.02), Vec3::new(x1 - x0 + 0.06, 0.06, 0.62), Quat::IDENTITY, plank());
    boxes.push((Vec3::new((x0 + x1) / 2.0, y + 0.44, z + 0.02), Vec3::new(x1 - x0, 0.88, 0.6)));
    // плитка за столом
    for i in 0..14 {
        for k in 0..3 {
            s.block(Vec3::new(x0 + 0.1 + i as f32 * 0.2, y + 0.98 + k as f32 * 0.19, -WIDE + T + 0.015), Vec3::new(0.19, 0.18, 0.02), Quat::IDENTITY, paint(Kind::Plaster, [0xe8dcc0, 0x7fa39a, 0xd9b27a][(i + k * 2) % 3]));
        }
    }
    // печь с чайником
    let p = Vec3::new(0.95, y + 0.88, z);
    s.block(p + Vec3::new(0.0, 0.02, 0.0), Vec3::new(0.56, 0.05, 0.46), Quat::IDENTITY, iron());
    s.block(Vec3::new(0.95, y + 0.42, z + 0.30), Vec3::new(0.40, 0.30, 0.03), Quat::IDENTITY, Paint { kind: Kind::Glow, color: rgb(0xff7a20) * 1.1, vary: 0.0 });
    s.lathe(p + Vec3::Y * 0.05, Quat::IDENTITY, &[(0.0, 0.0), (0.13, 0.0), (0.15, 0.08), (0.10, 0.17), (0.04, 0.19), (0.0, 0.22)], 18, copper());
    s.tube(&[p + Vec3::new(0.12, 0.12, 0.0), p + Vec3::new(0.21, 0.17, 0.0), p + Vec3::new(0.25, 0.24, 0.0)], &[0.03, 0.022, 0.016], 8, copper(), true, |_, _| 1.0);
    s.rod(p + Vec3::new(0.1, 0.02, -0.16), Vec3::new(0.95, roof_b(z) + 0.02, z - 0.12), 0.06, 0.06, 10, iron());
    // полка с кружками, кастрюли на крюках
    s.block(Vec3::new(-0.45, y + 1.62, -WIDE + T + 0.11), Vec3::new(1.7, 0.03, 0.2), Quat::IDENTITY, plank());
    for i in 0..9 {
        let q = Vec3::new(-1.2 + i as f32 * 0.19, y + 1.635, -WIDE + T + 0.11);
        let c = [0xb4633a, 0xe8dcc0, 0x5f7f78, 0xd9a24a][i % 4];
        s.lathe(q, Quat::IDENTITY, &[(0.04, 0.0), (0.055, 0.05), (0.052, 0.12), (0.045, 0.12), (0.0, 0.02)], 12, paint(Kind::Plaster, c));
    }
    s.rod(Vec3::new(-1.3, y + 1.48, z + 0.28), Vec3::new(0.5, y + 1.48, z + 0.28), 0.012, 0.012, 6, brass());
    for i in 0..5 {
        let q = Vec3::new(-1.12 + i as f32 * 0.36, y + 1.46, z + 0.28);
        let r = 0.07 + 0.012 * i as f32;
        s.rod(q, q - Vec3::Y * 0.16, 0.008, 0.008, 4, iron());
        s.lathe(q - Vec3::Y * (0.16 + r), Quat::from_rotation_x(FRAC_PI_2), &[(0.0, 0.03), (r, 0.03), (r * 1.05, -0.03)], 16, copper());
    }
    // стол на двоих
    let t = Vec3::new(1.72, y, 0.74);
    s.rod(t, t + Vec3::Y * 0.70, 0.09, 0.05, 10, oak());
    s.lathe(t + Vec3::Y * 0.70, Quat::IDENTITY, &[(0.0, 0.0), (0.38, 0.0), (0.40, 0.025), (0.38, 0.05), (0.0, 0.05)], 26, plank());
    boxes.push((t + Vec3::Y * 0.38, Vec3::new(0.6, 0.76, 0.6)));
    for x in [-0.62f32, 0.52] {
        s.rod(t + Vec3::new(x, 0.0, -0.02), t + Vec3::new(x, 0.43, -0.02), 0.12, 0.165, 12, plank());
        s.blob(t + Vec3::new(x, 0.45, -0.02), Vec3::new(0.17, 0.045, 0.17), 2, 0.0, 1.0, paint(Kind::Cloth, 0xb5482f), |_| 0.95, 0.0);
    }
    s.lathe(t + Vec3::new(-0.16, 0.75, 0.05), Quat::IDENTITY, &[(0.04, 0.0), (0.055, 0.08), (0.045, 0.08), (0.0, 0.02)], 12, paint(Kind::Plaster, 0xe8dcc0));
    s.lathe(t + Vec3::new(0.18, 0.75, -0.06), Quat::IDENTITY, &[(0.04, 0.0), (0.055, 0.08), (0.045, 0.08), (0.0, 0.02)], 12, paint(Kind::Plaster, 0x5f7f78));
    s.lathe(t + Vec3::new(0.02, 0.75, 0.12), Quat::IDENTITY, &[(0.03, 0.0), (0.05, 0.06), (0.022, 0.14), (0.028, 0.16)], 12, paint(Kind::Plaster, 0x4a6f8a));
    for i in 0..6 {
        let a = i as f32 * 1.05;
        let q = t + Vec3::new(0.02 + a.cos() * 0.05, 1.0 + 0.02 * (i % 2) as f32, 0.12 + a.sin() * 0.05);
        s.rod(t + Vec3::new(0.02, 0.88, 0.12), q, 0.004, 0.003, 4, paint(Kind::Leaf, 0x5f7f30));
        crate::land::flower(s, q, 0.035, rgb([0xe8718f, 0xf2c23e, 0xf0ebe0][i % 3]), 0.0);
    }
    // полочка трав у заднего окна, коврик, огоньки
    rug(s, Vec3::new(-0.4, y, 0.12), Vec2::new(2.0, 0.85), [0x4f6f5a, 0xe0c890, 0xa8472e]);
    for i in 0..7 {
        herbs(s, Vec3::new(-1.6 + i as f32 * 0.52, y + 2.28, 0.62), [0x7a9444, 0x9a7a4a, 0x6f8a3a, 0xa85a6a][i % 4]);
    }
    s.rod(Vec3::new(-1.9, y + 2.28, 0.62), Vec3::new(1.9, y + 2.28, 0.62), 0.012, 0.012, 6, oak());
    fairy_lights(s, Vec3::new(-l2(), y + 2.12, -0.55), Vec3::new(l2(), y + 2.12, -0.55), 0.10, 0.28);
    lantern(s, Vec3::new(-0.6, y + 2.12, 0.0), 0.9);
    s.rod(Vec3::new(-0.6, y + 2.34, 0.0), Vec3::new(-0.6, y + 2.85, 0.0), 0.01, 0.01, 4, iron());
}

fn l2() -> f32 {
    LONG_B - 0.15
}

/// Колесо дома отдельной сеткой: на ходу крутится.
pub fn wheel_mesh(r: f32) -> Mesh {
    let mut s = Sculpt::new((r * 100.0) as u64);
    wheel(&mut s, r, r * 0.16);
    s.build()
}

/// Боковая дверь первого дома: петля в нуле, полотно вдоль −X.
pub fn side_door() -> Mesh {
    let mut s = Sculpt::new(73);
    let h = Hole { x0: 0.02, x1: DOOR.width() - 0.02, y0: 0.02, y1: DOOR.y1 - DOOR.y0 - 0.02, arch: DOOR.arch };
    s.with(Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0)), |s| door_leaf(s, &h, true));
    s.build()
}

/// Дверь прохода, петля в нуле, полотно вдоль +Z.
pub fn gate_door() -> Mesh {
    let mut s = Sculpt::new(74);
    let h = Hole { x0: 0.02, x1: GATE.width() - 0.02, y0: 0.02, y1: GATE.y1 - GATE.y0 - 0.02, arch: GATE.arch };
    s.with(Transform::from_rotation(Quat::from_rotation_y(-FRAC_PI_2)), |s| door_leaf(s, &h, true));
    s.build()
}

/// Мостик: доски, петля в нуле, лежит вдоль +X.
pub fn bridge(len: f32) -> Mesh {
    let mut s = Sculpt::new(75);
    let n = 7;
    for i in 0..n {
        s.block(Vec3::new((i as f32 + 0.5) / n as f32 * len, -0.025, 0.0), Vec3::new(len / n as f32 * 0.95, 0.05, 1.16), Quat::IDENTITY, plank());
    }
    for z in [-0.42, 0.42] {
        s.beam(Vec3::new(0.0, -0.08, z), Vec3::new(len, -0.08, z), 0.09, 0.07, Vec3::Y, oak());
        s.rod(Vec3::new(-0.0, -0.02, z - 0.06), Vec3::new(0.0, -0.02, z + 0.06), 0.03, 0.03, 8, iron());
    }
    s.build()
}

/// Гармошка перехода длиной 1 (растягивается масштабом): дуги и парусина.
pub fn bellows() -> Mesh {
    let mut s = Sculpt::new(76);
    let ribs = 8;
    let prof = |t: f32, k: f32| {
        // низ слева — вверх — арка — низ справа
        let (w, h, r) = (0.64 * k, 1.60, 0.62 * k);
        let a = t * 3.0;
        if a < 1.0 {
            Vec3::new(0.0, FLOOR + h * a, w)
        } else if a < 2.0 {
            let q = (a - 1.0) * PI;
            Vec3::new(0.0, FLOOR + h + r * q.sin(), w * q.cos())
        } else {
            Vec3::new(0.0, FLOOR + h * (3.0 - a), -w)
        }
    };
    s.sheet(ribs * 6, 48, paint(Kind::Cloth, 0xd8bf8e).vary(0.0), 0.0, Vec2::new(2.2, 4.8), |u, v| {
        let fold = (u * ribs as f32 * PI).sin().abs();
        prof(1.0 - v, 1.0 + 0.075 * fold) + Vec3::X * u
    });
    for i in 0..=ribs {
        let x = i as f32 / ribs as f32;
        let p: Vec<Vec3> = (0..=30).map(|k| prof(k as f32 / 30.0, 0.985) + Vec3::X * x).collect();
        for q in p.windows(2) {
            s.beam(q[0], q[1], 0.035, 0.05, Vec3::X, oak());
        }
    }
    s.build()
}

/// Огоньки и коврик в переходе: видны, когда дома сцеплены. Длина `len`.
pub fn passage(len: f32) -> Mesh {
    let mut s = Sculpt::new(78);
    for z in [-0.42, 0.42] {
        fairy_lights(&mut s, Vec3::new(0.0, FLOOR + 1.98, z), Vec3::new(len, FLOOR + 1.98, z), 0.05, 0.22);
    }
    s.block(Vec3::new(len / 2.0, FLOOR + 0.012, 0.0), Vec3::new(len - 0.1, 0.014, 0.62), Quat::IDENTITY, paint(Kind::Cloth, 0x8a2f24).vary(0.0));
    for z in [-0.26, 0.26] {
        s.block(Vec3::new(len / 2.0, FLOOR + 0.016, z), Vec3::new(len - 0.12, 0.014, 0.05), Quat::IDENTITY, paint(Kind::Cloth, 0xd9b26a).vary(0.0));
    }
    s.build()
}

/// Рычаг сцепки: стойка отдельно, рукоять крутится вокруг нуля.
pub fn lever() -> Mesh {
    let mut s = Sculpt::new(79);
    s.rod(Vec3::ZERO, Vec3::Y * 0.78, 0.022, 0.018, 8, iron());
    s.rod(Vec3::Y * 0.74, Vec3::Y * 0.94, 0.032, 0.036, 10, paint(Kind::Wood, 0xa8402a));
    s.blob(Vec3::Y * 0.96, Vec3::splat(0.045), 1, 0.0, 1.0, brass(), |_| 1.0, 0.0);
    s.lathe(Vec3::ZERO, Quat::from_rotation_x(FRAC_PI_2), &[(0.0, -0.05), (0.09, -0.05), (0.09, 0.05), (0.0, 0.05)], 14, brass());
    s.build()
}

/// Цепи между домами: провисают от крюка к крюку. Длина 1 по X.
pub fn chains() -> Mesh {
    let mut s = Sculpt::new(80);
    for z in [-0.62f32, 0.62] {
        let n = 26;
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let at = Vec3::new(t, FLOOR - 0.24 - 0.34 * 4.0 * t * (1.0 - t), z);
            let slope = -0.34 * 4.0 * (1.0 - 2.0 * t);
            s.with(Transform::from_translation(at).with_rotation(Quat::from_rotation_z(slope.atan()) * Quat::from_rotation_x(if i % 2 == 0 { 0.0 } else { FRAC_PI_2 })), |s| {
                let ring: Vec<Vec3> = (0..=10).map(|k| { let a = k as f32 / 10.0 * TAU; Vec3::new(a.cos() * 0.036, a.sin() * 0.026, 0.0) }).collect();
                s.tube(&ring, &[0.009; 11], 5, iron(), false, |_, _| 1.0);
            });
        }
    }
    s.build()
}
