//! Где что стоит. Всё в координатах места (см. [`crate::land`]).

use bevy::prelude::*;

use crate::land::{edge, to_line, Land, CAMP, RING};
use crate::noise::{ss, Rng};
use crate::trees::SORTS;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum House {
    Thatched,
    Timbered,
}

/// Дом, где, куда фасадом (радианы, 0 — на +Z), номер.
pub const HOUSES: &[(House, Vec2, f32, u64)] = &[
    (House::Thatched, Vec2::new(30.5, -12.5), -0.92, 1),
    (House::Timbered, Vec2::new(11.0, -20.5), 1.30, 2),
    (House::Timbered, Vec2::new(33.8, -27.5), -1.40, 3),
    (House::Thatched, Vec2::new(14.6, -34.0), 1.35, 4),
    (House::Thatched, Vec2::new(-36.5, 2.5), 0.18, 5),
    (House::Timbered, Vec2::new(28.5, 13.0), -2.35, 6),
];

/// Фонарные столбы: где и куда крюк.
pub const POSTS: &[(Vec2, f32)] = &[
    (Vec2::new(-46.0, 10.8), -0.6), (Vec2::new(-28.5, 13.4), 0.9), (Vec2::new(-12.0, 12.4), 1.2), (Vec2::new(13.2, 10.2), 1.9),
    (Vec2::new(16.6, -4.6), 0.2), (Vec2::new(25.2, -8.6), 3.0), (Vec2::new(19.6, -23.0), 0.1), (Vec2::new(28.0, -20.6), 3.2), (Vec2::new(22.4, -31.6), 0.2),
];

pub const WELL: Vec2 = Vec2::new(16.4, -11.4);
/// Старое колесо за лесом, на лугу долины, и его радиус.
pub const WHEEL: Vec2 = Vec2::new(45.0, -100.0);
pub const WHEEL_R: f32 = 20.0;

/// Ровные площадки: середина и радиус.
pub fn flats() -> Vec<(Vec2, f32)> {
    HOUSES.iter().map(|h| (h.1, 5.2)).collect()
}

/// Дерево: вид, вариант, где, поворот, размер.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub sort: usize,
    pub seed: u64,
    pub at: Vec2,
    pub yaw: f32,
    pub size: f32,
}

/// Деревья, поставленные руками: рамка кадра и тень над лагерем.
const CHOSEN: &[(usize, u64, f32, f32, f32, f32)] = &[
    (1, 1, -17.5, -3.5, 0.4, 1.0),
    (0, 1, 38.5, -6.0, 2.0, 1.08),
    (1, 2, -24.0, -30.0, 1.0, 1.0),
    (3, 1, -4.0, -29.0, 3.0, 1.0),
    (0, 2, 2.0, -17.0, 5.0, 0.95),
    (3, 2, 21.0, -42.0, 2.2, 1.0),
    (1, 1, 41.0, -19.5, 4.1, 1.0),
    (0, 1, 13.5, 19.0, 0.9, 1.0),
    (3, 1, -9.0, 19.5, 2.4, 1.0),
    (1, 2, 6.4, 18.0, 2.6, 0.95),
    (0, 2, -10.8, -7.0, 1.7, 1.0),
    (4, 1, 20.5, -47.5, 0.3, 0.9),
    (4, 2, 37.5, -47.0, 1.3, 0.95),
];

pub fn trees(land: &Land) -> Vec<Tree> {
    let mut o: Vec<Tree> = CHOSEN.iter().map(|&(sort, seed, x, z, yaw, size)| Tree { sort, seed, at: Vec2::new(x, z), yaw, size }).collect();
    let mut g = Rng::new(20);
    // просвет от улицы к старому колесу
    let gap = [Vec2::new(24.5, -26.0), WHEEL];
    let clear = |p: Vec2| {
        let house = HOUSES.iter().map(|h| h.1.distance(p) - 7.6).fold(f32::MAX, f32::min);
        let wagons = ((p - Vec2::new(1.5, 2.0)) / Vec2::new(17.5, 9.5)).length() - 1.0;
        let (d, _) = to_line(&gap, p);
        let lane = d - 4.2 - 0.05 * p.distance(gap[0]);
        house.min(wagons * 9.0).min(lane).min(p.distance(CAMP) - 8.6).min(p.distance(RING) - 7.2).min(p.distance(WELL) - 5.0).min(land.off_path(p) - 2.6)
    };
    for _ in 0..9000 {
        let p = Vec2::new(g.s(80.0), g.s(62.0));
        let e = edge(p);
        if e > 1.20 || clear(p) < 0.0 {
            continue;
        }
        // к краю леса плотнее: за деревьями не видно долины
        let room = 8.6 - 4.2 * ss(0.55, 0.95, e);
        if o.iter().any(|t| t.at.distance(p) < room) {
            continue;
        }
        let small = clear(p) < 1.5 || e > 1.08;
        let sort = if small && g.f() < 0.8 { 4 } else { g.n(SORTS.len()) };
        o.push(Tree { sort, seed: 1 + g.n(2) as u64, at: p, yaw: g.r(0.0, 6.28), size: g.r(0.82, 1.12) });
    }
    o
}

/// Сколько места до ближайшего дома, ствола или колодца.
pub fn room(trees: &[Tree]) -> impl Fn(Vec2) -> f32 + '_ {
    let near = Buckets::new(trees);
    move |p| {
        let mut d = f32::MAX;
        for (_, q, yaw, _) in HOUSES {
            let l = Vec2::from_angle(*yaw).rotate(p - *q);
            let b = l.abs() - Vec2::new(3.1, 3.8);
            d = d.min(b.max(Vec2::ZERO).length() + b.max_element().min(0.0));
        }
        d = d.min(p.distance(WELL) - 1.05);
        for t in near.around(p) {
            d = d.min(t.at.distance(p) - SORTS[t.sort].girth * t.size * 1.35);
        }
        d
    }
}

/// Насколько темно на земле под кронами, у стен и под домами на колёсах, 0..1.
pub fn dark(trees: &[Tree]) -> impl Fn(Vec2) -> f32 + '_ {
    let room = room(trees);
    move |p| {
        let near = (-room(p).max(0.0) / 0.75).exp() * 0.75;
        let mut under = 0.0f32;
        for (x, l) in [(crate::wagon::A.x, 3.6), (crate::wagon::B_NEAR.x, 3.2)] {
            let q = (p - Vec2::new(x, crate::wagon::A.z)).abs() - Vec2::new(l, 1.15);
            under = under.max(0.55 * (1.0 - ss(0.0, 0.9, q.max(Vec2::ZERO).length())));
        }
        near.max(under)
    }
}

struct Buckets<'a> {
    cells: std::collections::HashMap<(i32, i32), Vec<&'a Tree>>,
}

impl<'a> Buckets<'a> {
    const SIDE: f32 = 8.0;
    fn key(p: Vec2) -> (i32, i32) {
        ((p.x / Self::SIDE).floor() as i32, (p.y / Self::SIDE).floor() as i32)
    }
    fn new(trees: &'a [Tree]) -> Self {
        let mut cells: std::collections::HashMap<_, Vec<&Tree>> = default();
        for t in trees {
            cells.entry(Self::key(t.at)).or_default().push(t);
        }
        Self { cells }
    }
    fn around(&self, p: Vec2) -> impl Iterator<Item = &&'a Tree> {
        let (x, z) = Self::key(p);
        (-1..=1).flat_map(move |i| (-1..=1).map(move |k| (x + i, z + k))).filter_map(|k| self.cells.get(&k)).flatten()
    }
}
