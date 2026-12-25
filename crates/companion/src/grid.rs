//! Где на карте можно пройти: сетка с высотой земли и ценой шага, поиск пути
//! в обход всего твёрдого. Чистый расчёт, без ECS: считается в своём потоке.

use bevy::prelude::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Сторона клетки большой карты, м.
pub const CELL: f32 = 0.25;
/// На столько от препятствия держится середина персонажа.
pub const GAP: f32 = 0.36;
/// Через такое ноги переступают сами.
const STEP: f32 = 0.34;
/// Ниже этого голова не проходит.
const HEAD: f32 = 1.75;

const ROAD: u8 = 10;
const GRASS: u8 = 14;

pub type Tri = [Vec3; 3];

/// Из чего строится сетка: всё в координатах мира.
#[derive(Default)]
pub struct Survey {
    /// Земля и дорога (по дороге идти приятнее).
    pub ground: Vec<Tri>,
    pub road: Vec<Tri>,
    /// Земля вперемешку с вещами на ней: пол — самая нижняя поверхность.
    pub mixed: Vec<Tri>,
    /// Постройки и камни.
    pub solid: Vec<Tri>,
    /// Стволы, огонь: середина, радиус.
    pub posts: Vec<(Vec3, f32)>,
    /// Невидимые стены.
    pub walls: Vec<(Vec3, Vec3)>,
    /// Ниже этой высоты — вода.
    pub water: f32,
}

/// Препятствие, которое может сдвинуться: дом на колёсах, дверь, ящик, человек.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub half: Vec3,
    /// Из мира в координаты коробки.
    pub inv: bevy::math::Affine3A,
}

impl Block {
    pub fn new(at: Vec3, rot: Quat, half: Vec3) -> Self {
        Self { half, inv: bevy::math::Affine3A::from_rotation_translation(rot, at).inverse() }
    }

    /// Мешает ли встать ногами в `feet`: проверяем тело по высоте.
    fn hits(&self, feet: Vec3, gap: f32) -> bool {
        [0.45, 0.8, 1.2, 1.6].iter().any(|h| {
            let q = Vec3::from(self.inv.transform_point3a((feet + Vec3::Y * *h).into()));
            let out = (q.abs() - self.half).max(Vec3::ZERO);
            Vec2::new(out.x, out.z).length() < gap && out.y < 0.12
        })
    }

    fn reach(&self) -> f32 {
        self.half.length()
    }

    pub fn center(&self) -> Vec3 {
        Vec3::from(self.inv.inverse().translation)
    }
}

pub struct Grid {
    pub x0: f32,
    pub z0: f32,
    pub w: usize,
    pub h: usize,
    pub cell: f32,
    pub height: Vec<f32>,
    /// 0 — нельзя, иначе цена метра.
    pub cost: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub points: Vec<Vec3>,
    /// Сколько метров не хватило до цели.
    pub short: f32,
}

/// Ближайшая к `p` точка отрезка `ab`, всё на плоскости.
fn on_segment(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
    let d = b - a;
    let t = if d.length_squared() < 1e-9 { 0.0 } else { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) };
    (a + d * t, t)
}

/// Высоты треугольника рядом с точкой `p` (не дальше `gap` в плане): от и до.
fn tri_near(t: &Tri, p: Vec2, gap: f32) -> Option<(f32, f32)> {
    let q = t.map(|v| Vec2::new(v.x, v.z));
    if let Some(y) = tri_height(t, p) {
        return Some((y, y));
    }
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for (i, k) in [(0, 1), (1, 2), (2, 0)] {
        let (c, u) = on_segment(p, q[i], q[k]);
        if c.distance(p) <= gap {
            let y = t[i].y + (t[k].y - t[i].y) * u;
            lo = lo.min(y);
            hi = hi.max(y);
        }
    }
    (lo <= hi).then_some((lo, hi))
}

fn tri_height(t: &Tri, p: Vec2) -> Option<f32> {
    let [a, b, c] = t.map(|v| Vec2::new(v.x, v.z));
    let d = (b - a).perp_dot(c - a);
    if d.abs() < 1e-7 {
        return None;
    }
    let u = (b - p).perp_dot(c - p) / d;
    let v = (c - p).perp_dot(a - p) / d;
    let w = 1.0 - u - v;
    (u >= -1e-4 && v >= -1e-4 && w >= -1e-4).then(|| t[0].y * u + t[1].y * v + t[2].y * w)
}

fn upward(t: &Tri) -> f32 {
    (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero().y.abs()
}

impl Grid {
    /// Пустая сетка: никуда нельзя.
    pub fn empty(lo: Vec2, hi: Vec2, cell: f32) -> Self {
        let w = ((hi.x - lo.x) / cell).ceil().max(1.0) as usize;
        let h = ((hi.y - lo.y) / cell).ceil().max(1.0) as usize;
        Self { x0: lo.x, z0: lo.y, w, h, cell, height: vec![f32::MIN; w * h], cost: vec![0; w * h] }
    }

    pub fn build(lo: Vec2, hi: Vec2, s: &Survey) -> Self {
        let mut g = Self::empty(lo, hi, CELL);
        let mut low = vec![f32::MAX; g.height.len()];
        for t in s.mixed.iter().filter(|t| upward(t) > 0.5) {
            g.under(t, 0.0, |_, i, p| {
                if let Some(y) = tri_height(t, p) {
                    low[i] = low[i].min(y);
                }
            });
        }
        for (i, y) in low.into_iter().enumerate() {
            if y < f32::MAX {
                (g.height[i], g.cost[i]) = (y, GRASS);
            }
        }
        for (list, cost) in [(&s.ground, GRASS), (&s.road, ROAD)] {
            for t in list {
                g.under(t, 0.0, |g, i, p| {
                    if let Some(y) = tri_height(t, p)
                        && y >= g.height[i]
                    {
                        (g.height[i], g.cost[i]) = (y, cost);
                    }
                });
            }
        }
        // низкие ровные верхушки построек — тоже пол: крыльцо, площадка
        for _ in 0..2 {
            for t in s.solid.iter().filter(|t| upward(t) > 0.8) {
                g.under(t, 0.0, |g, i, p| {
                    if let Some(y) = tri_height(t, p)
                        && y > g.height[i]
                        && y < g.height[i] + STEP
                    {
                        g.height[i] = y;
                    }
                });
            }
        }
        for t in s.solid.iter().chain(&s.mixed) {
            g.under(t, GAP, |g, i, p| {
                let h = g.height[i];
                if let Some((lo, hi)) = tri_near(t, p, GAP)
                    && hi > h + STEP
                    && lo < h + HEAD
                {
                    g.cost[i] = 0;
                }
            });
        }
        for (c, r) in &s.posts {
            g.near(Vec2::new(c.x, c.z), r + GAP, |g, i, _| {
                if (g.height[i] - c.y).abs() < 3.0 {
                    g.cost[i] = 0;
                }
            });
        }
        for (a, b) in &s.walls {
            let t = [*a, *b, *b];
            g.under(&t, GAP, |g, i, p| {
                let (c, _) = on_segment(p, Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
                if c.distance(p) < GAP {
                    g.cost[i] = 0;
                }
            });
        }
        for i in 0..g.cost.len() {
            if g.height[i] < s.water {
                g.cost[i] = 0;
            }
        }
        g.steep();
        g
    }

    /// Обрывы и крутые склоны: перепад больше шага на соседней клетке.
    fn steep(&mut self) {
        let tall = self.cell * 1.05;
        let mut bad = vec![];
        for z in 1..self.h.saturating_sub(1) {
            for x in 1..self.w.saturating_sub(1) {
                let i = z * self.w + x;
                if self.cost[i] == 0 {
                    continue;
                }
                let y = self.height[i];
                if [i - 1, i + 1, i - self.w, i + self.w].iter().any(|k| y - self.height[*k] > tall.max(STEP) || self.height[*k] - y > STEP * 2.0) {
                    bad.push(i);
                }
            }
        }
        for i in bad {
            self.cost[i] = 0;
        }
    }

    /// Клетки под треугольником, раздутым на `gap`.
    fn under(&mut self, t: &Tri, gap: f32, mut f: impl FnMut(&mut Self, usize, Vec2)) {
        let lo = t[0].min(t[1]).min(t[2]);
        let hi = t[0].max(t[1]).max(t[2]);
        self.window(Vec2::new(lo.x - gap, lo.z - gap), Vec2::new(hi.x + gap, hi.z + gap), &mut f);
    }

    fn near(&mut self, c: Vec2, r: f32, mut f: impl FnMut(&mut Self, usize, Vec2)) {
        self.window(c - r, c + r, &mut |g, i, p| {
            if p.distance(c) < r {
                f(g, i, p)
            }
        });
    }

    fn window(&mut self, lo: Vec2, hi: Vec2, f: &mut impl FnMut(&mut Self, usize, Vec2)) {
        let a = |v: f32, o: f32, n: usize| (((v - o) / self.cell - 0.5).ceil().max(0.0) as usize).min(n);
        let b = |v: f32, o: f32, n: usize| (((v - o) / self.cell - 0.5).floor() + 1.0).clamp(0.0, n as f32) as usize;
        let (xa, xb, za, zb) = (a(lo.x, self.x0, self.w), b(hi.x, self.x0, self.w), a(lo.y, self.z0, self.h), b(hi.y, self.z0, self.h));
        for z in za..zb {
            for x in xa..xb {
                let p = Vec2::new(self.x0 + (x as f32 + 0.5) * self.cell, self.z0 + (z as f32 + 0.5) * self.cell);
                f(self, z * self.w + x, p);
            }
        }
    }

    pub fn index(&self, p: Vec3) -> Option<usize> {
        let (x, z) = ((p.x - self.x0) / self.cell, (p.z - self.z0) / self.cell);
        (x >= 0.0 && z >= 0.0 && (x as usize) < self.w && (z as usize) < self.h).then(|| z as usize * self.w + x as usize)
    }

    pub fn center(&self, i: usize) -> Vec3 {
        let (x, z) = (i % self.w, i / self.w);
        Vec3::new(self.x0 + (x as f32 + 0.5) * self.cell, self.height[i], self.z0 + (z as f32 + 0.5) * self.cell)
    }

    /// Ближайшая клетка не дальше `r`, на которую годится встать.
    pub fn nearest(&self, p: Vec3, r: f32, free: impl Fn(usize) -> bool) -> Option<usize> {
        let n = (r / self.cell).ceil() as i32;
        let (cx, cz) = (((p.x - self.x0) / self.cell).floor() as i32, ((p.z - self.z0) / self.cell).floor() as i32);
        let mut best: Option<(f32, usize)> = None;
        for dz in -n..=n {
            for dx in -n..=n {
                let (x, z) = (cx + dx, cz + dz);
                if x < 0 || z < 0 || x >= self.w as i32 || z >= self.h as i32 {
                    continue;
                }
                let i = z as usize * self.w + x as usize;
                let c = self.center(i);
                // чужая высота (под обрывом, на полу дома) считается далёкой
                let d = Vec2::new(c.x - p.x, c.z - p.z).length() + (c.y - p.y).abs() * 0.7;
                if d <= r + 1.0 && best.is_none_or(|b| d < b.0) && free(i) {
                    best = Some((d, i));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Клетки, занятые тем, что сейчас стоит на карте.
    fn mask(&self, blocks: &[Block], gap: f32) -> Vec<u64> {
        let mut m = vec![0u64; self.cost.len().div_ceil(64)];
        for b in blocks {
            let (c, r) = (b.center(), b.reach() + gap);
            let to = |v: f32, o: f32, n: usize| ((v - o) / self.cell).clamp(0.0, n as f32) as usize;
            for z in to(c.z - r, self.z0, self.h)..to(c.z + r + self.cell, self.z0, self.h) {
                for x in to(c.x - r, self.x0, self.w)..to(c.x + r + self.cell, self.x0, self.w) {
                    let i = z * self.w + x;
                    if self.cost[i] != 0 && b.hits(self.center(i), gap) {
                        m[i / 64] |= 1 << (i % 64);
                    }
                }
            }
        }
        m
    }

    /// Путь от `from` к `to`, остановиться не ближе `near`. Не дойти до самой
    /// цели — вернётся путь до ближайшего к ней места.
    pub fn path(&self, from: Vec3, to: Vec3, near: f32, blocks: &[Block], gap: f32) -> Option<Path> {
        let busy = self.mask(blocks, gap);
        let free = |i: usize| self.cost[i] != 0 && busy[i / 64] >> (i % 64) & 1 == 0;
        let start = self.nearest(from, 2.5, free)?;
        let goal = self.nearest(to, near.max(self.cell) + 3.0, free).unwrap_or_else(|| self.index(to).unwrap_or(start));
        let target = self.center(goal);
        let flat = |a: Vec3, b: Vec3| Vec2::new(a.x - b.x, a.z - b.z).length();
        // метр стоит 10–14, спуски дороже; берём с запасом: путь чуть длиннее,
        // зато ищется вдесятеро быстрее
        let guess = |i: usize| flat(self.center(i), target) * 17.0;

        let mut score = vec![f32::MAX; self.cost.len()];
        let mut back = vec![u32::MAX; self.cost.len()];
        let mut open = BinaryHeap::new();
        score[start] = 0.0;
        open.push(Node { f: guess(start), i: start });
        let (mut best, mut end) = ((guess(start), start), None);
        let mut seen = 0u32;
        while let Some(Node { f, i }) = open.pop() {
            if f > score[i] + guess(i) + 1e-3 {
                continue;
            }
            seen += 1;
            if i == goal || (near > 0.0 && flat(self.center(i), to) <= near && (self.height[i] - to.y).abs() < 1.2) {
                end = Some(i);
                break;
            }
            if guess(i) < best.0 {
                best = (guess(i), i);
            }
            if seen > 5_000_000 {
                break;
            }
            let (x, z) = ((i % self.w) as i32, (i / self.w) as i32);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= self.w as i32 || nz >= self.h as i32 {
                    continue;
                }
                let n = nz as usize * self.w + nx as usize;
                if !free(n) || (self.height[n] - self.height[i]).abs() > STEP {
                    continue;
                }
                // угол не срезаем
                if dx != 0 && dz != 0 && (!free(z as usize * self.w + nx as usize) || !free(nz as usize * self.w + x as usize)) {
                    continue;
                }
                let len = self.cell * if dx != 0 && dz != 0 { 1.4142 } else { 1.0 };
                let climb = (self.height[n] - self.height[i]).abs() * 12.0;
                let s = score[i] + len * self.cost[n] as f32 + climb;
                if s < score[n] {
                    score[n] = s;
                    back[n] = i as u32;
                    open.push(Node { f: s + guess(n), i: n });
                }
            }
        }
        let end = end.unwrap_or(best.1);
        let mut cells = vec![end];
        while back[*cells.last()?] != u32::MAX {
            cells.push(back[*cells.last()?] as usize);
        }
        cells.reverse();
        let points = self.straighten(&cells, &free);
        let short = (flat(self.center(end), to) - near).max(0.0);
        Some(Path { points, short })
    }

    /// Убрать лишние изломы там, где можно пройти прямо.
    fn straighten(&self, cells: &[usize], free: &impl Fn(usize) -> bool) -> Vec<Vec3> {
        let reach = (10.0 / self.cell) as usize;
        let mut out = vec![self.center(cells[0])];
        let mut a = 0;
        while a + 1 < cells.len() {
            let mut b = (a + reach).min(cells.len() - 1);
            while b > a + 1 && !self.clear(cells[a], cells[b], free) {
                b = (a + (b - a) * 3 / 4).max(a + 1);
            }
            out.push(self.center(cells[b]));
            a = b;
        }
        out
    }

    fn clear(&self, a: usize, b: usize, free: &impl Fn(usize) -> bool) -> bool {
        let (p, q) = (self.center(a), self.center(b));
        let n = (Vec2::new(p.x - q.x, p.z - q.z).length() / (self.cell * 0.4)).ceil() as usize;
        let mut last = p.y;
        (0..=n).all(|k| {
            let Some(i) = self.index(p.lerp(q, k as f32 / n.max(1) as f32)) else { return false };
            let ok = free(i) && (self.height[i] - last).abs() < STEP && self.cost[i] <= self.cost[a].max(self.cost[b]);
            last = self.height[i];
            ok
        })
    }
}

struct Node {
    f: f32,
    i: usize,
}
impl PartialEq for Node {
    fn eq(&self, o: &Self) -> bool {
        self.f == o.f
    }
}
impl Eq for Node {}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [Tri; 2] {
        let v = |x, z| Vec3::new(x, y, z);
        [[v(x0, z0), v(x1, z0), v(x1, z1)], [v(x0, z0), v(x1, z1), v(x0, z1)]]
    }

    fn wall(a: Vec2, b: Vec2, h: f32) -> [Tri; 2] {
        let (p, q) = (Vec3::new(a.x, 0.0, a.y), Vec3::new(b.x, 0.0, b.y));
        let up = Vec3::Y * h;
        [[p, q, q + up], [p, q + up, p + up]]
    }

    fn survey() -> Survey {
        Survey { ground: quad(-10.0, 10.0, -10.0, 10.0, 0.0).into(), water: -5.0, ..default() }
    }

    fn grid(s: &Survey) -> Grid {
        Grid::build(Vec2::splat(-10.0), Vec2::splat(10.0), s)
    }

    /// Расстояние от точки до ломаной пути.
    fn clearance(p: &Path, at: Vec2) -> f32 {
        p.points.windows(2).map(|w| on_segment(at, Vec2::new(w[0].x, w[0].z), Vec2::new(w[1].x, w[1].z)).0.distance(at)).fold(f32::MAX, f32::min)
    }

    #[test]
    fn goes_round_a_tree() {
        let mut s = survey();
        s.posts.push((Vec3::ZERO, 0.4));
        let p = grid(&s).path(Vec3::new(-6.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0), 0.0, &[], GAP).unwrap();
        assert!(p.short < 0.3, "{p:?}");
        assert!(clearance(&p, Vec2::ZERO) > 0.6, "{p:?}");
    }

    #[test]
    fn finds_the_gap_in_a_wall_and_never_crosses_it() {
        let mut s = survey();
        s.solid.extend(wall(Vec2::new(0.0, -10.0), Vec2::new(0.0, 4.0), 2.0));
        s.solid.extend(wall(Vec2::new(0.0, 5.2), Vec2::new(0.0, 10.0), 2.0));
        let p = grid(&s).path(Vec3::new(-6.0, 0.0, -6.0), Vec3::new(6.0, 0.0, -6.0), 0.0, &[], GAP).unwrap();
        assert!(p.short < 0.3);
        for w in p.points.windows(2) {
            if w[0].x.signum() != w[1].x.signum() {
                let z = w[0].z + (w[1].z - w[0].z) * (-w[0].x / (w[1].x - w[0].x));
                assert!((4.0..5.2).contains(&z), "прошёл сквозь стену на {z}");
            }
        }
    }

    #[test]
    fn low_step_is_walked_over_and_a_table_is_not() {
        let mut s = survey();
        s.solid.extend(quad(-1.0, 1.0, -10.0, 10.0, 0.2));
        let g = grid(&s);
        assert!((g.height[g.index(Vec3::ZERO).unwrap()] - 0.2).abs() < 1e-3);
        assert!(g.path(Vec3::NEG_X * 5.0, Vec3::X * 5.0, 0.0, &[], GAP).unwrap().short < 0.3);
        s.solid.extend(quad(-1.0, 1.0, -10.0, 10.0, 0.8));
        assert!(grid(&s).path(Vec3::NEG_X * 5.0, Vec3::X * 5.0, 0.0, &[], GAP).unwrap().short > 3.0);
    }

    #[test]
    fn furniture_on_the_meadow_is_not_the_floor() {
        let mut s = Survey { mixed: quad(-10.0, 10.0, -10.0, 10.0, 0.0).into(), water: -5.0, ..default() };
        s.mixed.extend(quad(-0.5, 0.5, -0.5, 0.5, 0.7));
        let g = grid(&s);
        let i = g.index(Vec3::ZERO).unwrap();
        assert_eq!((g.height[i], g.cost[i]), (0.0, 0));
    }

    #[test]
    fn a_parked_house_is_in_the_way_until_it_leaves() {
        let g = grid(&survey());
        let house = Block::new(Vec3::Y, Quat::from_rotation_y(0.4), Vec3::new(1.2, 1.0, 4.0));
        let (a, b) = (Vec3::NEG_X * 6.0, Vec3::X * 6.0);
        let round = g.path(a, b, 0.0, &[house], GAP).unwrap();
        assert!(round.points.len() > 2 && round.short < 0.3);
        assert_eq!(g.path(a, b, 0.0, &[], GAP).unwrap().points.last(), round.points.last());
    }

    #[test]
    fn cliffs_are_not_paths() {
        let mut s = Survey { water: -50.0, ..default() };
        s.ground.extend(quad(-10.0, 0.0, -10.0, 10.0, 0.0));
        s.ground.extend(quad(0.0, 10.0, -10.0, 10.0, -8.0));
        let p = grid(&s).path(Vec3::NEG_X * 5.0, Vec3::new(5.0, -8.0, 0.0), 0.0, &[], GAP).unwrap();
        assert!(p.short > 4.0);
    }
}
