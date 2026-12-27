//! Хижины: каменный цоколь, белёные стены в балках, солома или дранка, окна с
//! витражом, цветы под окнами, плющ. Фасад смотрит на +Z, ноль — земля.

use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

use crate::mesh::{paint, Hole, Kind, Paint, Sculpt};
use crate::noise::{noise, rgb, Rng};

pub fn oak() -> Paint {
    paint(Kind::Wood, 0x84603f)
}
pub fn plank() -> Paint {
    paint(Kind::Wood, 0xad8055)
}
pub fn iron() -> Paint {
    paint(Kind::Metal, 0x4c4a4a).vary(0.05)
}
pub fn copper() -> Paint {
    paint(Kind::Metal, 0xb06a48).vary(0.06)
}
pub fn brass() -> Paint {
    paint(Kind::Metal, 0xd0a04c).vary(0.04)
}
pub fn lime() -> Paint {
    paint(Kind::Plaster, 0xf2e2bf).vary(0.03)
}
pub fn straw() -> Paint {
    paint(Kind::Thatch, 0xd9ba7c).vary(0.04)
}
pub fn warm() -> Vec3 {
    rgb(0xffb052) * 1.15
}

/// Дранка по поверхности `f(вдоль, вниз)`: ряды внахлёст, у каждой свой тон и наклон.
pub fn shingles(s: &mut Sculpt, cols: usize, rows: usize, p: Paint, lift: f32, f: impl Fn(f32, f32) -> Vec3) {
    for k in (0..rows).rev() {
        for i in 0..cols {
            let shift = if k % 2 == 0 { 0.0 } else { 0.5 };
            let j = s.rng.s(0.10);
            let (u0, u1) = (((i as f32 + shift) / cols as f32).min(1.0), ((i as f32 + shift + 1.0) / cols as f32).min(1.0));
            if u1 - u0 < 0.2 / cols as f32 {
                continue;
            }
            let gap = 0.03 / cols as f32;
            let (v0, v1) = ((k as f32 - 0.25) / rows as f32, ((k as f32 + 1.0 + j) / rows as f32).min(1.02));
            let v0 = v0.max(0.0);
            let e = 0.01;
            let um = (u0 + u1) * 0.5;
            let vm = (v0 + v1) * 0.5;
            let n = (f(um, vm + e) - f(um, vm - e)).cross(f(um + e, vm) - f(um - e, vm)).normalize_or(Vec3::Y);
            let up = lift * s.rng.r(0.75, 1.35);
            let tilt = s.rng.s(0.012);
            let a = f(u0 + gap, v0) + n * lift * 0.25;
            let b = f(u1 - gap, v0) + n * lift * 0.25;
            let c = f(u1 - gap, v1) + n * (up + tilt);
            let d = f(u0 + gap, v1) + n * (up - tilt);
            s.face2([b, a, d, c], p, 0.35, 1.0);
            let t = n * -up;
            s.face([d, d + t * 1.6, c + t * 1.6, c], p.dim(0.35), 0.3);
        }
    }
}

/// Дверь из досок в арке. Петли слева. Полотно в плоскости XY, лицом к +Z.
pub fn door_leaf(s: &mut Sculpt, h: &Hole, window: bool) {
    let n = 7;
    let w = h.width() / n as f32;
    for i in 0..n {
        let x = h.x0 + (i as f32 + 0.5) * w;
        let top = h.top(x + if x < h.mid() { -w * 0.35 } else { w * 0.35 });
        s.block(Vec3::new(x, (h.y0 + top) * 0.5, 0.0), Vec3::new(w * 0.97, top - h.y0, 0.055), Quat::IDENTITY, plank().dim(0.9));
    }
    for y in [0.22, 0.72] {
        let y = h.y0 + (h.y1 - h.y0) * y;
        s.block(Vec3::new(h.mid(), y, 0.035), Vec3::new(h.width() * 0.96, 0.11, 0.03), Quat::IDENTITY, oak());
        s.block(Vec3::new(h.x0 + h.width() * 0.32, y, 0.055), Vec3::new(h.width() * 0.6, 0.05, 0.015), Quat::IDENTITY, iron());
        s.rod(Vec3::new(h.x0, y - 0.06, 0.05), Vec3::new(h.x0, y + 0.06, 0.05), 0.02, 0.02, 8, iron());
    }
    let k = Vec3::new(h.x1 - 0.11, h.y0 + (h.y1 - h.y0) * 0.47, 0.075);
    s.blob(k, Vec3::splat(0.035), 1, 0.0, 1.0, brass(), |_| 1.0, 0.0);
    if window {
        let g = Hole::new(h.mid(), h.width() * 0.40, h.y0 + (h.y1 - h.y0) * 0.56, h.y0 + (h.y1 - h.y0) * 0.86, 1.0);
        s.with(Transform::from_xyz(0.0, 0.0, 0.036), |s| {
            s.glass(&g, 0.0, true, warm() * 0.8);
            s.trim(&g, 0.045, 0.03, 0.005, false, oak());
        });
        s.with(Transform::from_xyz(0.0, 0.0, -0.036).with_rotation(Quat::from_rotation_y(PI)), |s| {
            let g = Hole { x0: -g.x1, x1: -g.x0, ..g };
            s.glass(&g, 0.0, true, warm() * 0.8);
            s.trim(&g, 0.045, 0.03, 0.005, false, oak());
        });
    }
}

/// Ящик с цветами под окном.
pub fn flower_box(s: &mut Sculpt, at: Vec3, w: f32) {
    s.block(at, Vec3::new(w, 0.17, 0.20), Quat::IDENTITY, plank());
    for i in 0..4 {
        s.block(at + Vec3::new((i as f32 / 3.0 - 0.5) * w * 0.96, 0.0, 0.105), Vec3::new(0.035, 0.18, 0.02), Quat::IDENTITY, oak());
    }
    let n = (w / 0.16) as usize;
    let mut g = Rng::new((at.x * 100.0 + at.y * 37.0 + at.z * 11.0) as i64 as u64);
    for i in 0..n {
        let q = at + Vec3::new((i as f32 / (n - 1) as f32 - 0.5) * w * 0.92, 0.13 + g.s(0.03), 0.03 + g.s(0.04));
        crate::trees::cap(s, q, Vec3::new(0.14, 0.12, 0.13), 26, 0.085, 0, rgb(0x2c4a1c), rgb(0x86a03c), |_| 0.6, 0.06);
        for _ in 0..4 {
            let d = Vec3::new(g.s(1.0), g.r(0.2, 1.0), g.r(-0.2, 1.0)).normalize();
            let c = g.pick(&[0xf0ebe0u32, 0xe8718f, 0xd84a5a, 0xf2c23e, 0xb68ae6, 0xf3a0b8]);
            crate::land::flower(s, q + d * 0.14, g.r(0.028, 0.045), rgb(c), 0.06);
        }
    }
}

/// Окно в стене: стекло, рама, крестовина, при желании ящик с цветами и ставни.
pub fn window(s: &mut Sculpt, h: &Hole, z: f32, stained: bool, flowers: bool, shutters: bool) {
    s.glass(h, z - 0.07, stained, warm());
    s.trim(h, 0.09, 0.09, z + 0.02, true, oak());
    s.block(Vec3::new(h.mid(), (h.y0 + h.y1) * 0.5, z - 0.045), Vec3::new(0.035, h.y1 - h.y0, 0.04), Quat::IDENTITY, oak());
    s.block(Vec3::new(h.mid(), h.y0 + (h.y1 - h.y0) * 0.55, z - 0.045), Vec3::new(h.width(), 0.035, 0.04), Quat::IDENTITY, oak());
    if shutters {
        for sg in [-1.0, 1.0] {
            let w = h.width() * 0.52;
            let x = h.mid() + sg * (h.width() * 0.5 + w * 0.5 + 0.06);
            let hh = h.y1 - h.y0;
            for i in 0..3 {
                s.block(Vec3::new(x + (i as f32 - 1.0) * w / 3.0, h.y0 + hh * 0.48, z + 0.05), Vec3::new(w / 3.1, hh * 0.97, 0.035), Quat::from_rotation_y(-sg * 0.12), paint(Kind::Wood, 0x5f7a58));
            }
            for y in [0.2, 0.75] {
                s.block(Vec3::new(x, h.y0 + hh * y, z + 0.075), Vec3::new(w * 0.95, 0.06, 0.02), Quat::from_rotation_y(-sg * 0.12), oak());
            }
        }
    }
    if flowers {
        flower_box(s, Vec3::new(h.mid(), h.y0 - 0.17, z + 0.17), h.width() + 0.24);
    }
}

/// Плющ по стене: от земли вверх, лицом к +Z.
pub fn ivy(s: &mut Sculpt, x: f32, w: f32, top: f32, z: f32, n: usize) {
    let (dark, light) = (rgb(0x233f1c), rgb(0x64853a));
    for _ in 0..n * 2 {
        let y = s.rng.f().powf(1.35) * top;
        let spread = w * (1.0 - 0.65 * y / top) * (0.6 + 0.8 * noise(Vec3::new(y * 1.4, x, 3.0)));
        let q = x + s.rng.s(1.0) * spread * 0.5 + 0.25 * (y * 1.6 + x).sin();
        let l = s.rng.r(0.07, 0.135);
        let a = s.rng.s(0.9);
        let d = Vec3::new(a.sin(), -a.cos(), 0.35).normalize();
        let sd = Vec3::new(a.cos(), a.sin(), 0.0);
        let t = s.rng.r(0.1, 0.85);
        let zz = z + 0.03 + s.rng.f() * 0.05;
        s.leaf(Vec3::new(q, y, zz), d * l, sd, l * 0.9, Vec3::new(0.0, 0.35, 1.0).normalize(), dark.lerp(light, t), Kind::Leaf, 0.75, 0.05);
    }
}

pub struct Built {
    pub mesh: Mesh,
    /// Коробки столкновений: середина, полный размер, поворот вокруг Y.
    pub boxes: Vec<(Vec3, Vec3, f32)>,
    pub lamps: Vec<Vec3>,
    pub smoke: Option<Vec3>,
}

fn chimney(s: &mut Sculpt, at: Vec3, h: f32) -> Vec3 {
    let m = paint(Kind::Masonry, 0x97907f);
    s.block(at + Vec3::Y * h * 0.5, Vec3::new(0.85, h, 0.8), Quat::IDENTITY, m);
    s.block(at + Vec3::Y * (h + 0.05), Vec3::new(1.05, 0.16, 1.0), Quat::IDENTITY, paint(Kind::Stone, 0x8d877a));
    for (x, z) in [(-0.33, -0.3), (0.33, -0.3), (0.33, 0.3), (-0.33, 0.3)] {
        s.block(at + Vec3::new(x, h + 0.26, z), Vec3::new(0.16, 0.3, 0.16), Quat::IDENTITY, paint(Kind::Stone, 0x8d877a));
    }
    s.block(at + Vec3::Y * (h + 0.44), Vec3::new(1.0, 0.09, 0.95), Quat::from_rotation_z(0.03), paint(Kind::Stone, 0x7d776c));
    at + Vec3::Y * (h + 0.5)
}

/// Соломенная хижина с фасадом-щипцом, как справа на картинке со сказочным лесом.
pub fn thatched(seed: u64) -> Built {
    let mut s = Sculpt::new(300 + seed);
    let mut g = Rng::new(300 + seed);
    let (w, d, wall) = (g.r(5.4, 6.1), g.r(6.6, 7.6), g.r(2.25, 2.5));
    let ridge = wall + w * g.r(0.60, 0.68);
    let foot = 0.42;
    let (hw, hd) = (w / 2.0, d / 2.0);
    let slope = (ridge - wall) / hw;
    let gable = move |x: f32| ridge - x.abs() * slope;
    // цоколь
    for (at, size) in [(Vec3::new(0.0, 0.0, hd), Vec3::new(w + 0.24, foot * 2.0, 0.34)), (Vec3::new(0.0, 0.0, -hd), Vec3::new(w + 0.24, foot * 2.0, 0.34)), (Vec3::new(hw, 0.0, 0.0), Vec3::new(0.34, foot * 2.0, d + 0.2)), (Vec3::new(-hw, 0.0, 0.0), Vec3::new(0.34, foot * 2.0, d + 0.2))] {
        s.block_ao(at, size, Quat::IDENTITY, paint(Kind::Masonry, 0x9a9484), 0.8);
    }
    let door = Hole::new(-w * 0.12, 1.02, foot, foot + 2.02, 0.95);
    let side = Hole::new(w * 0.29, 0.72, foot + 0.82, foot + 1.72, 0.8);
    let up = Hole::new(0.05, 0.66, wall + 0.42, wall + 1.36, 0.9);
    // фасад и задняя стена
    s.with(Transform::from_xyz(0.0, 0.0, hd), |s| {
        s.wall(-hw, hw, foot, gable, 0.2, &[door, side, up], lime(), lime());
        window(s, &side, 0.0, true, true, false);
        window(s, &up, 0.0, true, false, false);
        s.trim(&door, 0.16, 0.16, 0.03, false, oak());
        s.with(Transform::from_xyz(0.0, 0.0, -0.09), |s| door_leaf(s, &door, true));
    });
    s.with(Transform::from_xyz(0.0, 0.0, -hd).with_rotation(Quat::from_rotation_y(PI)), |s| {
        let q = Hole::new(0.0, 0.8, foot + 0.85, foot + 1.75, 0.8);
        s.wall(-hw, hw, foot, gable, 0.2, &[q], lime(), lime());
        window(s, &q, 0.0, false, false, false);
        timber(s, hw, foot, wall, ridge, &[q]);
    });
    s.with(Transform::from_xyz(0.0, 0.0, hd), |s| timber(s, hw, foot, wall, ridge, &[door, side, up]));
    // боковые стены
    for sg in [-1.0f32, 1.0] {
        s.with(Transform::from_xyz(sg * hw, 0.0, 0.0).with_rotation(Quat::from_rotation_y(sg * FRAC_PI_2)), |s| {
            let a = Hole::new(-d * 0.24, 0.8, foot + 0.72, foot + 1.62, 0.8);
            let b = Hole::new(d * 0.24, 0.8, foot + 0.72, foot + 1.62, 0.8);
            s.wall(-hd, hd, foot, |_| wall + 0.05, 0.2, &[a, b], lime(), lime());
            window(s, &a, 0.0, true, true, true);
            window(s, &b, 0.0, true, true, true);
            for x in [-hd, -d * 0.02, hd] {
                s.beam(Vec3::new(x, foot, 0.04), Vec3::new(x, wall, 0.04), 0.2, 0.14, Vec3::Z, oak());
            }
            for y in [foot + 0.08, wall - 0.04] {
                s.beam(Vec3::new(-hd, y, 0.05), Vec3::new(hd, y, 0.05), 0.19, 0.15, Vec3::Z, oak());
            }
            for x in [-1.0f32, 1.0] {
                s.beam(Vec3::new(x * (hd - 0.1), foot + 1.1, 0.03), Vec3::new(x * (hd - 0.85), wall - 0.05, 0.03), 0.13, 0.1, Vec3::Z, oak());
            }
            ivy(s, d * 0.44, 1.5, wall * 1.05, 0.02, 420);
        });
    }
    // солома: одно полотно через конёк, с провисом и круглыми краями
    let over = 0.72;
    let roof = move |along: f32, across: f32, lift: f32| {
        let z = (along * 2.0 - 1.0) * (hd + 0.62);
        let k = across * 2.0 - 1.0;
        let bow = ((k * k + 0.010).sqrt() - 0.1) / (1.005 - 0.1);
        let x = k * (hw + over);
        let sag = -0.16 * (along * PI).sin() + 0.10 * ((along * 2.0 - 1.0).abs()).powf(3.0);
        let round = -0.30 * ((along * 2.0 - 1.0).abs()).powf(9.0) - 0.16 * k.abs().powf(10.0);
        let y = ridge + 0.36 + sag + round - bow * (hw + over) * slope * (0.965 + 0.035 * bow);
        let wav = (noise(Vec3::new(z * 1.1, k * 5.0, seed as f32)) - 0.5) * 0.14;
        Vec3::new(x, y + wav + lift, z)
    };
    s.sheet(26, 40, straw(), 0.34, Vec2::new(d + 1.2, w * 1.8), |u, v| roof(u, v, 0.0));
    s.sheet(26, 8, straw().dim(0.82), 0.10, Vec2::new(d + 1.2, 1.6), |u, v| roof(u, 0.5 + (v - 0.5) * (0.20 + 0.035 * (u * 60.0).sin().abs()), 0.11));
    fringe(&mut s, 700, move |u, v| roof(u, v, -0.16));
    // навес над дверью
    let (dx, top) = (door.mid(), door.y1 + 0.62);
    let hood = move |u: f32, v: f32| {
        let k = v * 2.0 - 1.0;
        Vec3::new(dx + k * 1.12, top - (k * k + 0.02).sqrt() * 0.78 + 0.05 * (u * 3.0).sin(), hd - 0.12 + u * 1.15)
    };
    s.sheet(8, 16, straw(), 0.20, Vec2::new(1.2, 2.6), hood);
    for sg in [-1.0, 1.0] {
        s.beam(Vec3::new(dx + sg * 0.72, foot + 1.25, hd + 0.08), Vec3::new(dx + sg * 0.78, top - 0.62, hd + 0.78), 0.1, 0.1, Vec3::X, oak());
        s.beam(Vec3::new(dx + sg * 0.80, top - 0.70, hd), Vec3::new(dx + sg * 0.80, top - 0.66, hd + 0.98), 0.1, 0.1, Vec3::Y, oak());
    }
    // ступени
    for (i, y) in [0.30f32, 0.12].iter().enumerate() {
        s.block(Vec3::new(dx, *y - 0.1, hd + 0.42 + i as f32 * 0.36), Vec3::new(1.5 + i as f32 * 0.3, 0.24, 0.5), Quat::from_rotation_y(g.s(0.05)), paint(Kind::Stone, 0x9a9486));
    }
    ivy(&mut s, -hw + 0.55, 1.2, wall * 1.25, hd + 0.02, 520);
    let smoke = chimney(&mut s, Vec3::new(hw * 0.45, wall + 0.6, -hd * 0.42), ridge - wall + 0.5);
    let lamp = Vec3::new(dx + 0.86, foot + 1.72, hd + 0.34);
    lantern(&mut s, lamp, 0.85);
    s.beam(lamp + Vec3::new(0.0, 0.30, -0.32), lamp + Vec3::new(0.0, 0.30, 0.03), 0.035, 0.035, Vec3::Y, iron());
    beds(&mut s, hw, hd, dx, seed);
    let boxes = vec![(Vec3::new(0.0, wall / 2.0, 0.0), Vec3::new(w + 0.3, wall + 0.4, d + 0.3), 0.0), (Vec3::new(0.0, (wall + ridge) / 2.0, 0.0), Vec3::new(w * 0.6, ridge - wall, d + 0.6), 0.0)];
    Built { mesh: s.build(), boxes, lamps: vec![lamp], smoke: Some(smoke) }
}

/// Балки на щипце: стойки, обвязка, подкосы, стропила.
fn timber(s: &mut Sculpt, hw: f32, foot: f32, wall: f32, ridge: f32, holes: &[Hole]) {
    let z = 0.04;
    let slope = (ridge - wall) / hw;
    let free = |x: f32, y0: f32, y1: f32| holes.iter().all(|h| x < h.x0 - 0.06 || x > h.x1 + 0.06 || y1 < h.y0 || y0 > h.y1);
    for y in [foot + 0.08, wall - 0.02] {
        // нижняя обвязка обрывается у двери
        let mut cuts = vec![-hw];
        for h in holes.iter().filter(|h| h.y0 < y + 0.1 && h.y1 > y - 0.1) {
            cuts.extend([h.x0 - 0.08, h.x1 + 0.08]);
        }
        cuts.push(hw);
        for c in cuts.chunks(2) {
            s.beam(Vec3::new(c[0], y, z + 0.01), Vec3::new(c[1], y, z + 0.01), 0.2, 0.15, Vec3::Z, oak());
        }
    }
    for x in [-hw + 0.02, hw - 0.02] {
        s.beam(Vec3::new(x, foot, z), Vec3::new(x, wall, z), 0.22, 0.17, Vec3::Z, oak());
    }
    for k in [-0.56f32, 0.13, 0.62] {
        let x = k * hw;
        if free(x, foot, wall) {
            s.beam(Vec3::new(x, foot, z), Vec3::new(x, wall, z), 0.15, 0.12, Vec3::Z, oak());
        }
    }
    // подкосы дугой
    for sg in [-1.0f32, 1.0] {
        let p: Vec<Vec3> = (0..6).map(|i| { let t = i as f32 / 5.0; Vec3::new(sg * (hw - 0.05 - 0.75 * t - 0.12 * (t * PI).sin()), wall - 0.85 + 0.8 * t, z) }).collect();
        if free(sg * (hw - 0.45), wall - 0.8, wall) {
            for q in p.windows(2) {
                s.beam(q[0], q[1], 0.13, 0.1, Vec3::Z, oak());
            }
        }
        // в щипце: стойки и дуги к коньку
        let x = sg * hw * 0.34;
        if free(x, wall, wall + 1.0) {
            s.beam(Vec3::new(x, wall, z), Vec3::new(x, ridge - x.abs() * slope - 0.05, z), 0.13, 0.1, Vec3::Z, oak());
        }
        let q: Vec<Vec3> = (0..7).map(|i| { let t = i as f32 / 6.0; Vec3::new(sg * hw * (0.86 - 0.50 * t), wall + 0.05 + (ridge - wall) * (0.52 * t.powf(0.7)) * 0.9, z) }).collect();
        for q in q.windows(2) {
            s.beam(q[0], q[1], 0.12, 0.1, Vec3::Z, oak());
        }
        s.beam(Vec3::new(sg * (hw + 0.5), wall - 0.5 * slope - 0.06, z + 0.42), Vec3::new(0.0, ridge - 0.06, z + 0.42), 0.20, 0.10, Vec3::Z, oak().dim(0.85));
    }
    if free(0.0, ridge - 1.0, ridge) {
        s.beam(Vec3::new(0.0, ridge - 1.05, z), Vec3::new(0.0, ridge - 0.1, z), 0.14, 0.1, Vec3::Z, oak());
    }
}

/// Торчащие соломины по краям полотна.
fn fringe(s: &mut Sculpt, n: usize, f: impl Fn(f32, f32) -> Vec3) {
    let c = rgb(0xc9a45c);
    for _ in 0..n {
        let (a, b) = (s.rng.f(), s.rng.f());
        let (u, v, du, dv) = match (b * 4.0) as i32 { 0 => (a, 0.004, 0.0, -1.0), 1 => (a, 0.996, 0.0, 1.0), 2 => (0.004, a, -1.0, 0.0), _ => (0.996, a, 1.0, 0.0) };
        let p = f(u, v);
        let e = 0.02;
        let out = (f(u, v) - f(u - du * e, v - dv * e)).normalize_or(Vec3::Y);
        let l = s.rng.r(0.08, 0.26);
        let d = (out + s.rng.dir() * 0.25 - Vec3::Y * 0.35).normalize();
        let side = d.any_orthonormal_vector();
        let t = s.rng.r(0.55, 1.15);
        let p = p + s.rng.dir() * 0.10;
        s.leaf(p, d * l, side, 0.022, (Vec3::Y + out).normalize(), c * t, Kind::Grass, 0.8, 0.02);
    }
}

/// Клумбы вдоль фасада.
fn beds(s: &mut Sculpt, hw: f32, hd: f32, door: f32, seed: u64) {
    let mut g = Rng::new(seed * 77 + 5);
    for i in 0..26 {
        let x = -hw - 0.2 + i as f32 / 25.0 * (hw * 2.0 + 0.4);
        if (x - door).abs() < 1.0 {
            continue;
        }
        let q = Vec3::new(x, 0.12, hd + 0.45 + g.s(0.18));
        crate::trees::cap(s, q, Vec3::new(0.26, 0.24, 0.26), 30, 0.13, 0, rgb(0x27431a), rgb(0x7e9838), |_| 0.55, 0.12);
        for _ in 0..5 {
            let d = Vec3::new(g.s(1.0), g.r(0.35, 1.0), g.r(-0.3, 1.0)).normalize();
            let c = g.pick(&[0xf0ebe0u32, 0xe8718f, 0xc94a78, 0xf2c23e, 0x9a7ae0, 0xf3a0b8, 0xe06a3a]);
            crate::land::flower(s, q + d * 0.27, g.r(0.035, 0.06), rgb(c), 0.12);
        }
    }
}

/// Двухэтажный дом: камень снизу, балки и побелка сверху, дранка в мху.
pub fn timbered(seed: u64) -> Built {
    let mut s = Sculpt::new(600 + seed);
    let mut g = Rng::new(600 + seed);
    let (w, d) = (g.r(5.0, 5.6), g.r(6.0, 6.8));
    let (low, jut) = (2.45, 0.42);
    let wall = low + 2.25;
    let (hw, hd) = (w / 2.0, d / 2.0);
    let (uw, ud) = (hw + jut * 0.6, hd + jut);
    let ridge = wall + uw * 1.12;
    let slope = (ridge - wall) / uw;
    let stone = paint(Kind::Masonry, 0xa39b88).vary(0.02);
    let door = Hole::new(w * 0.16, 1.05, 0.12, 2.12, 0.95);
    let shop = Hole::new(-w * 0.24, 1.25, 0.85, 1.9, 0.35);
    s.with(Transform::from_xyz(0.0, 0.0, hd), |s| {
        s.wall(-hw, hw, -0.3, |_| low, 0.25, &[door, shop], stone, lime());
        window(s, &shop, 0.0, false, true, false);
        s.trim(&door, 0.17, 0.14, 0.03, false, oak());
        s.with(Transform::from_xyz(0.0, 0.0, -0.1), |s| door_leaf(s, &door, true));
    });
    for (t, l) in [(Transform::from_xyz(0.0, 0.0, -hd).with_rotation(Quat::from_rotation_y(PI)), hw), (Transform::from_xyz(hw, 0.0, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2)), hd), (Transform::from_xyz(-hw, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)), hd)] {
        s.with(t, |s| {
            let q = Hole::new(0.0, 0.8, 0.9, 1.75, 0.8);
            s.wall(-l, l, -0.3, |_| low, 0.25, &[q], stone, lime());
            window(s, &q, 0.0, false, false, true);
        });
    }
    // верхний этаж нависает на балках
    for i in 0..7 {
        let x = -uw + 0.15 + i as f32 / 6.0 * (uw * 2.0 - 0.3);
        s.beam(Vec3::new(x, low + 0.06, -ud - 0.08), Vec3::new(x, low + 0.06, ud + 0.12), 0.16, 0.18, Vec3::Y, oak());
    }
    s.block_ao(Vec3::new(0.0, low + 0.2, 0.0), Vec3::new(uw * 2.0, 0.12, ud * 2.0), Quat::IDENTITY, plank().dim(0.7), 0.5);
    let gable = move |x: f32| ridge - x.abs() * slope;
    for sg in [1.0f32, -1.0] {
        s.with(Transform::from_xyz(0.0, 0.0, sg * ud).with_rotation(Quat::from_rotation_y(if sg > 0.0 { 0.0 } else { PI })), |s| {
            let a = Hole::new(-uw * 0.44, 0.82, low + 0.95, low + 1.95, 0.25);
            let b = Hole::new(uw * 0.44, 0.82, low + 0.95, low + 1.95, 0.25);
            let c = Hole::new(0.0, 0.6, wall + 0.6, wall + 1.45, 0.9);
            s.wall(-uw, uw, low + 0.2, gable, 0.18, &[a, b, c], lime(), lime());
            window(s, &a, 0.0, true, sg > 0.0, false);
            window(s, &b, 0.0, true, sg > 0.0, false);
            window(s, &c, 0.0, true, false, false);
            timber(s, uw, low + 0.2, wall, ridge, &[a, b, c]);
        });
        s.with(Transform::from_xyz(sg * uw, 0.0, 0.0).with_rotation(Quat::from_rotation_y(sg * FRAC_PI_2)), |s| {
            let a = Hole::new(-ud * 0.45, 0.8, low + 0.95, low + 1.85, 0.25);
            let b = Hole::new(ud * 0.45, 0.8, low + 0.95, low + 1.85, 0.25);
            s.wall(-ud, ud, low + 0.2, |_| wall + 0.05, 0.18, &[a, b], lime(), lime());
            window(s, &a, 0.0, true, false, false);
            window(s, &b, 0.0, true, true, false);
            for x in [-ud, 0.0, ud] {
                s.beam(Vec3::new(x, low + 0.2, 0.04), Vec3::new(x, wall, 0.04), 0.18, 0.14, Vec3::Z, oak());
            }
            for x in [-1.0f32, 1.0] {
                s.beam(Vec3::new(x * 0.1, low + 0.3, 0.03), Vec3::new(x * ud * 0.18, wall, 0.03), 0.12, 0.1, Vec3::Z, oak());
                s.beam(Vec3::new(x * (ud - 0.1), low + 1.3, 0.03), Vec3::new(x * (ud - 0.8), wall, 0.03), 0.12, 0.1, Vec3::Z, oak());
            }
            for y in [low + 0.28, wall - 0.03] {
                s.beam(Vec3::new(-ud, y, 0.05), Vec3::new(ud, y, 0.05), 0.18, 0.15, Vec3::Z, oak());
            }
        });
    }
    // дранка, с изломом у карниза и прогнутым коньком
    let over = 0.55;
    let tile = paint(Kind::Tile, 0xb56a3c).vary(0.3);
    for sg in [-1.0f32, 1.0] {
        let f = move |u: f32, v: f32| {
            let z = -sg * (u * 2.0 - 1.0) * (ud + 0.5);
            let x = v * (uw + over);
            let y = ridge + 0.14 - x * slope + 0.28 * v.powf(3.0) - 0.14 * (u * PI).sin();
            Vec3::new(sg * x, y, z)
        };
        s.sheet(10, 8, oak().dim(0.5), 0.07, Vec2::new(7.0, 4.0), move |u, v| f(u, v) - Vec3::Y * 0.03);
        shingles(&mut s, 26, 17, tile, 0.05, f);
    }
    for i in 0..20 {
        let u = (i as f32 + 0.5) / 20.0;
        let z = (u * 2.0 - 1.0) * (ud + 0.5);
        let y = ridge + 0.20 - 0.14 * (u * PI).sin();
        s.block(Vec3::new(0.0, y, z), Vec3::new(0.34, 0.09, (ud * 2.0 + 1.0) / 20.0 * 1.12), Quat::from_rotation_x(s.rng.clone().s(0.05)), tile.dim(0.8));
    }
    // слуховое окно
    let smoke = chimney(&mut s, Vec3::new(-uw * 0.42, wall + 0.4, -ud * 0.35), ridge - wall + 0.6);
    s.block(Vec3::new(door.mid(), 0.02, hd + 0.4), Vec3::new(1.6, 0.22, 0.6), Quat::IDENTITY, paint(Kind::Stone, 0x9a9486));
    let lamp = Vec3::new(door.x1 + 0.42, 1.78, hd + 0.32);
    lantern(&mut s, lamp, 0.85);
    s.beam(lamp + Vec3::new(0.0, 0.30, -0.32), lamp + Vec3::new(0.0, 0.30, 0.03), 0.035, 0.035, Vec3::Y, iron());
    ivy(&mut s, hw - 0.3, 1.1, wall, hd + 0.02, 200);
    s.with(Transform::from_xyz(-hw, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)), |s| ivy(s, hd - 0.8, 2.2, wall * 1.1, 0.03, 800));
    beds(&mut s, hw, hd, door.mid(), seed + 9);
    let boxes = vec![(Vec3::new(0.0, low / 2.0, 0.0), Vec3::new(w + 0.1, low, d + 0.1), 0.0), (Vec3::new(0.0, (low + ridge) / 2.0, 0.0), Vec3::new(uw * 2.0, ridge - low, ud * 2.0), 0.0)];
    Built { mesh: s.build(), boxes, lamps: vec![lamp], smoke: Some(smoke) }
}

/// Фонарь: шестигранный, с крышкой; `at` — середина огонька.
pub fn lantern(s: &mut Sculpt, at: Vec3, k: f32) {
    let q = Quat::IDENTITY;
    s.lathe(at - Vec3::Y * 0.13 * k, q, &[(0.0, 0.0), (0.085 * k, 0.0), (0.095 * k, 0.03 * k), (0.07 * k, 0.045 * k)], 6, iron());
    s.lathe(at - Vec3::Y * 0.085 * k, q, &[(0.062 * k, 0.0), (0.082 * k, 0.16 * k)], 6, Paint { kind: Kind::Glow, color: warm() * 1.7, vary: 0.0 });
    for i in 0..6 {
        let a = i as f32 / 6.0 * PI * 2.0;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        s.beam(at + d * 0.066 * k - Vec3::Y * 0.085 * k, at + d * 0.088 * k + Vec3::Y * 0.08 * k, 0.012 * k, 0.012 * k, d, iron());
    }
    s.lathe(at + Vec3::Y * 0.075 * k, q, &[(0.118 * k, 0.0), (0.105 * k, 0.03 * k), (0.035 * k, 0.10 * k), (0.02 * k, 0.13 * k), (0.0, 0.135 * k)], 6, iron());
    let ring: Vec<Vec3> = (0..=10).map(|i| { let a = i as f32 / 10.0 * PI * 2.0; at + Vec3::new(a.cos() * 0.035 * k, 0.245 * k + a.sin() * 0.035 * k, 0.0) }).collect();
    s.tube(&ring, &[0.007 * k; 11], 5, iron(), false, |_, _| 1.0);
}
