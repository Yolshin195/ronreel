//! Разметка карты для ходьбы: где можно ходить, препятствия, полы на
//! разной высоте (салон, ступенька, мостки), места, куда можно сесть,
//! и именованные точки. Плюс поиск пути и столкновения — без Bevy.
//!
//! Все координаты в осях движка на плоскости пола: (x, z).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BinaryHeap};

pub type XZ = (f32, f32);

/// Прямоугольник по осям: от `min` до `max`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub min: XZ,
    pub max: XZ,
}

impl Rect {
    pub fn contains(&self, p: XZ) -> bool {
        p.0 >= self.min.0 && p.0 <= self.max.0 && p.1 >= self.min.1 && p.1 <= self.max.1
    }

    /// Расстояние от точки до прямоугольника (0 внутри).
    pub fn distance(&self, p: XZ) -> f32 {
        let dx = (self.min.0 - p.0).max(0.0).max(p.0 - self.max.0);
        let dz = (self.min.1 - p.1).max(0.0).max(p.1 - self.max.1);
        (dx * dx + dz * dz).sqrt()
    }
}

/// Круг.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Circle {
    pub center: XZ,
    pub radius: f32,
}

/// Пол на высоте `height` в прямоугольнике (салон, ступенька, мостки).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Floor {
    pub area: Rect,
    pub height: f32,
}

/// Комната: камера, которая следит за персонажем внутри, не выходит за стены.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub area: Rect,
    pub floor: f32,
    pub ceiling: f32,
}

/// Место, куда можно сесть.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    /// Точка актёра, когда он сидит (x, y, z): y — уже с высотой сиденья.
    pub at: (f32, f32, f32),
    /// Куда смотрит сидящий, градусы: 0 — +Z, 90 — +X.
    pub yaw: f32,
    /// Откуда подходят и куда встают (на полу).
    pub stand: XZ,
}

/// Разметка карты.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NavDef {
    /// Где можно ходить: объединение кругов и прямоугольников.
    #[serde(default)]
    pub walk_circles: Vec<Circle>,
    #[serde(default)]
    pub walk_rects: Vec<Rect>,
    /// Препятствия: стены, мебель, деревья, костёр.
    #[serde(default)]
    pub blocks: Vec<Rect>,
    #[serde(default)]
    pub circles: Vec<Circle>,
    /// Полы выше земли. Где пола нет — высота 0.
    #[serde(default)]
    pub floors: Vec<Floor>,
    /// Комнаты (для камеры).
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub seats: BTreeMap<String, Seat>,
    /// Именованные точки на полу.
    #[serde(default)]
    pub points: BTreeMap<String, XZ>,
}

/// Радиус персонажа для столкновений и путей.
pub const RADIUS: f32 = 0.22;
const CELL: f32 = 0.15;

impl NavDef {
    /// Внутри разрешённой зоны (без учёта препятствий).
    pub fn in_area(&self, p: XZ) -> bool {
        self.walk_circles.iter().any(|c| dist(p, c.center) <= c.radius) || self.walk_rects.iter().any(|r| r.contains(p))
    }

    /// Можно стоять в точке персонажем радиуса `r`.
    pub fn free(&self, p: XZ, r: f32) -> bool {
        self.in_area(p)
            && self.blocks.iter().all(|b| b.distance(p) >= r)
            && self.circles.iter().all(|c| dist(p, c.center) >= c.radius + r)
    }

    /// Высота пола в точке.
    pub fn floor(&self, p: XZ) -> f32 {
        self.floors.iter().filter(|f| f.area.contains(p)).map(|f| f.height).fold(0.0, f32::max)
    }

    /// Комната, в которой точка.
    pub fn room(&self, p: XZ) -> Option<&Room> {
        self.rooms.iter().find(|r| r.area.contains(p))
    }

    /// Сдвиг из `from` в `to` со скольжением вдоль препятствий: если прямо
    /// нельзя, пробуем по каждой оси отдельно.
    pub fn slide(&self, from: XZ, to: XZ, r: f32) -> XZ {
        if self.free(to, r) {
            return to;
        }
        let x_only = (to.0, from.1);
        let z_only = (from.0, to.1);
        let dx = (to.0 - from.0).abs();
        let dz = (to.1 - from.1).abs();
        let (first, second) = if dx >= dz { (x_only, z_only) } else { (z_only, x_only) };
        if self.free(first, r) {
            first
        } else if self.free(second, r) {
            second
        } else {
            from
        }
    }

    /// Ближайшая свободная точка к `p` (по спирали), если `p` занята.
    pub fn nearest_free(&self, p: XZ, r: f32) -> Option<XZ> {
        if self.free(p, r) {
            return Some(p);
        }
        for ring in 1..60 {
            let d = ring as f32 * 0.1;
            for k in 0..(8 * ring) {
                let a = k as f32 / (8 * ring) as f32 * std::f32::consts::TAU;
                let q = (p.0 + d * a.cos(), p.1 + d * a.sin());
                if self.free(q, r) {
                    return Some(q);
                }
            }
        }
        None
    }

    /// Найти точку по имени: именованная точка, место (подход к нему).
    pub fn place(&self, name: &str) -> Option<XZ> {
        self.points.get(name).copied().or_else(|| self.seats.get(name).map(|s| s.stand))
    }

    /// Путь от `from` до `to` (ломаная на полу, включая обе точки).
    /// `None` — не дойти.
    pub fn path(&self, from: XZ, to: XZ) -> Option<Vec<XZ>> {
        let grid = Grid::new(self);
        grid.path(self, from, to)
    }
}

fn dist(a: XZ, b: XZ) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Длина ломаной.
pub fn path_length(p: &[XZ]) -> f32 {
    p.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Точка на ломаной на доле `t` (0..1) её длины.
pub fn along(p: &[XZ], t: f32) -> XZ {
    if p.len() < 2 {
        return p.first().copied().unwrap_or((0.0, 0.0));
    }
    let total = path_length(p);
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in p.windows(2) {
        let d = dist(w[0], w[1]);
        if left <= d && d > 0.0 {
            let k = left / d;
            return (w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k);
        }
        left -= d;
    }
    *p.last().unwrap()
}

struct Grid {
    origin: XZ,
    w: usize,
    h: usize,
    free: Vec<bool>,
}

impl Grid {
    fn new(nav: &NavDef) -> Grid {
        let mut lo = (f32::MAX, f32::MAX);
        let mut hi = (f32::MIN, f32::MIN);
        for c in &nav.walk_circles {
            lo = (lo.0.min(c.center.0 - c.radius), lo.1.min(c.center.1 - c.radius));
            hi = (hi.0.max(c.center.0 + c.radius), hi.1.max(c.center.1 + c.radius));
        }
        for r in &nav.walk_rects {
            lo = (lo.0.min(r.min.0), lo.1.min(r.min.1));
            hi = (hi.0.max(r.max.0), hi.1.max(r.max.1));
        }
        if lo.0 > hi.0 {
            return Grid { origin: (0.0, 0.0), w: 0, h: 0, free: vec![] };
        }
        let w = ((hi.0 - lo.0) / CELL).ceil() as usize + 1;
        let h = ((hi.1 - lo.1) / CELL).ceil() as usize + 1;
        let mut free = vec![false; w * h];
        for j in 0..h {
            for i in 0..w {
                let p = (lo.0 + i as f32 * CELL, lo.1 + j as f32 * CELL);
                // чуть больше радиуса: путь не трётся о стены
                free[j * w + i] = nav.free(p, RADIUS + 0.04);
            }
        }
        Grid { origin: lo, w, h, free }
    }

    fn cell(&self, p: XZ) -> Option<(usize, usize)> {
        let i = ((p.0 - self.origin.0) / CELL).round();
        let j = ((p.1 - self.origin.1) / CELL).round();
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.w && (j as usize) < self.h).then(|| (i as usize, j as usize))
    }

    fn pos(&self, i: usize, j: usize) -> XZ {
        (self.origin.0 + i as f32 * CELL, self.origin.1 + j as f32 * CELL)
    }

    /// Ближайшая свободная клетка.
    fn snap(&self, p: XZ) -> Option<(usize, usize)> {
        let (ci, cj) = self.cell(p).unwrap_or((0, 0));
        for r in 0..40i64 {
            let mut best: Option<((usize, usize), f32)> = None;
            for dj in -r..=r {
                for di in -r..=r {
                    if di.abs() != r && dj.abs() != r {
                        continue;
                    }
                    let (i, j) = (ci as i64 + di, cj as i64 + dj);
                    if i < 0 || j < 0 || i as usize >= self.w || j as usize >= self.h {
                        continue;
                    }
                    let (i, j) = (i as usize, j as usize);
                    if self.free[j * self.w + i] {
                        let d = dist(self.pos(i, j), p);
                        if best.is_none_or(|(_, bd)| d < bd) {
                            best = Some(((i, j), d));
                        }
                    }
                }
            }
            if let Some((c, _)) = best {
                return Some(c);
            }
        }
        None
    }

    fn path(&self, nav: &NavDef, from: XZ, to: XZ) -> Option<Vec<XZ>> {
        if self.w == 0 {
            return None;
        }
        let start = self.snap(from)?;
        let goal = self.snap(to)?;
        let idx = |c: (usize, usize)| c.1 * self.w + c.0;
        let mut came = vec![usize::MAX; self.w * self.h];
        let mut cost = vec![f32::MAX; self.w * self.h];
        let mut open = BinaryHeap::new();
        cost[idx(start)] = 0.0;
        open.push(Node(0.0, idx(start)));
        let gpos = self.pos(goal.0, goal.1);
        while let Some(Node(_, cur)) = open.pop() {
            if cur == idx(goal) {
                break;
            }
            let (ci, cj) = (cur % self.w, cur / self.w);
            for (di, dj, step) in [
                (1i64, 0i64, 1.0f32),
                (-1, 0, 1.0),
                (0, 1, 1.0),
                (0, -1, 1.0),
                (1, 1, 1.414),
                (1, -1, 1.414),
                (-1, 1, 1.414),
                (-1, -1, 1.414),
            ] {
                let (ni, nj) = (ci as i64 + di, cj as i64 + dj);
                if ni < 0 || nj < 0 || ni as usize >= self.w || nj as usize >= self.h {
                    continue;
                }
                let n = nj as usize * self.w + ni as usize;
                if !self.free[n] {
                    continue;
                }
                // по диагонали — только если оба соседа свободны (не срезаем угол)
                if di != 0 && dj != 0
                    && (!self.free[cj * self.w + ni as usize] || !self.free[nj as usize * self.w + ci])
                {
                    continue;
                }
                let c = cost[cur] + step * CELL;
                if c < cost[n] {
                    cost[n] = c;
                    came[n] = cur;
                    let h = dist(self.pos(ni as usize, nj as usize), gpos);
                    open.push(Node(c + h, n));
                }
            }
        }
        if cost[idx(goal)] == f32::MAX {
            return None;
        }
        let mut cells = vec![idx(goal)];
        while *cells.last().unwrap() != idx(start) {
            cells.push(came[*cells.last().unwrap()]);
        }
        cells.reverse();
        let mut pts: Vec<XZ> = cells.iter().map(|&c| self.pos(c % self.w, c / self.w)).collect();
        if nav.free(from, RADIUS) {
            pts[0] = from;
        } else {
            pts.insert(0, from);
        }
        if nav.free(to, RADIUS) {
            *pts.last_mut().unwrap() = to;
        }
        Some(simplify(nav, &pts))
    }
}

/// Выпрямить путь: выкинуть точки, между соседями которых видно напрямую.
fn simplify(nav: &NavDef, pts: &[XZ]) -> Vec<XZ> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i < pts.len() - 1 {
        let mut j = pts.len() - 1;
        while j > i + 1 && !clear(nav, pts[i], pts[j]) {
            j -= 1;
        }
        out.push(pts[j]);
        i = j;
    }
    out
}

fn clear(nav: &NavDef, a: XZ, b: XZ) -> bool {
    let n = (dist(a, b) / 0.07).ceil().max(1.0) as usize;
    (0..=n).all(|k| {
        let t = k as f32 / n as f32;
        let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        nav.free(p, RADIUS + 0.02) || (k == 0 || k == n)
    })
}

#[derive(PartialEq)]
struct Node(f32, usize);
impl Eq for Node {}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Комната 4×4 со стеной посередине и проёмом-дверью.
    fn room() -> NavDef {
        NavDef {
            walk_rects: vec![Rect { min: (0.0, 0.0), max: (4.0, 4.0) }],
            blocks: vec![
                Rect { min: (1.9, 0.0), max: (2.1, 2.8) },
                Rect { min: (1.9, 3.6), max: (2.1, 4.0) },
            ],
            floors: vec![Floor { area: Rect { min: (2.1, 0.0), max: (4.0, 4.0) }, height: 0.6 }],
            ..Default::default()
        }
    }

    #[test]
    fn path_goes_through_the_door() {
        let nav = room();
        let p = nav.path((1.0, 1.0), (3.0, 1.0)).expect("путь есть");
        assert!(p.iter().any(|q| q.1 > 2.8), "путь идёт через проём: {p:?}");
        assert_eq!(*p.first().unwrap(), (1.0, 1.0));
        assert_eq!(*p.last().unwrap(), (3.0, 1.0));
        assert!(path_length(&p) > 4.0);
    }

    #[test]
    fn walls_block_and_slide() {
        let nav = room();
        assert!(!nav.free((2.0, 1.0), RADIUS));
        let s = nav.slide((1.6, 1.0), (1.8, 1.3), RADIUS);
        assert!(s.0 < 1.7 && s.1 > 1.2, "скользит вдоль стены: {s:?}");
    }

    #[test]
    fn floors_and_points() {
        let nav = room();
        assert_eq!(nav.floor((3.0, 1.0)), 0.6);
        assert_eq!(nav.floor((1.0, 1.0)), 0.0);
        assert_eq!(along(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0)], 0.75), (2.0, 1.0));
    }

    #[test]
    fn unreachable_is_none() {
        let mut nav = room();
        nav.blocks.push(Rect { min: (1.9, 2.8), max: (2.1, 3.6) });
        assert!(nav.path((1.0, 1.0), (3.0, 1.0)).is_none());
    }
}
