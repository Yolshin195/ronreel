//! Кольцевая дорога: точка по пройденному пути и чужие фургоны, которые едут
//! по своей полосе с включёнными фарами.

use bevy::prelude::*;

use crate::material::DuskMaterial;
use crate::{WorldTime, BLENDER_TO_BEVY};

/// Середина полотна кольца с длиной вдоль пути.
#[derive(Resource, Clone, Debug)]
pub struct Road {
    pub points: Vec<Vec3>,
    /// Путь от начала до каждой точки.
    along: Vec<f32>,
    pub length: f32,
    /// Просёлок от кольца до дальней деревни.
    pub lane: Vec<Vec3>,
}

impl Road {
    pub fn new(points: &[Vec3]) -> Self {
        let mut total = vec![0.0];
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            total.push(total.last().unwrap() + a.distance(*b));
        }
        let length = total.pop().unwrap_or(0.0);
        Self { points: points.to_vec(), along: total, length, lane: vec![] }
    }

    pub fn with_lane(mut self, lane: &[Vec3]) -> Self {
        self.lane = lane.to_vec();
        self
    }

    /// Ближайшая точка просёлка: номер, если до неё ближе, чем до кольца.
    pub fn on_lane(&self, p: Vec3) -> Option<usize> {
        let far = |q: Vec3| (q - p).with_y(0.0).length();
        let i = (0..self.lane.len()).min_by(|a, b| far(self.lane[*a]).total_cmp(&far(self.lane[*b])))?;
        (far(self.lane[i]) + 1.0 < far(self.near(p).0)).then_some(i)
    }

    /// Куда вернуть машину: место на ближайшей дороге и куда она идёт.
    /// `forward` — куда машина смотрит. На кольце — своя полоса, просёлок
    /// узкий, там середина.
    pub fn back_to(&self, p: Vec3, forward: Vec3) -> (Vec3, Vec3) {
        let (at, dir, side) = match self.on_lane(p) {
            Some(i) => {
                let i = i.clamp(1, self.lane.len().max(3) - 2);
                (self.lane[i], (self.lane[i + 1] - self.lane[i - 1]).normalize_or(Vec3::NEG_Z), 0.0)
            }
            None => {
                let (at, dir) = self.near(p);
                (at, dir, 1.45)
            }
        };
        let dir = if dir.dot(forward) < 0.0 { -dir } else { dir };
        (at + dir.cross(Vec3::Y).normalize_or_zero() * side, dir)
    }

    /// Сколько метров от начала до ближайшего к `p` места дороги.
    pub fn along(&self, p: Vec3) -> f32 {
        let s = (0..(self.length / 2.0) as usize).map(|i| i as f32 * 2.0).min_by(|a, b| self.at(*a, 0.0).0.distance_squared(p).total_cmp(&self.at(*b, 0.0).0.distance_squared(p)));
        s.unwrap_or(0.0)
    }

    /// Ближайшее место на дороге: точка оси и куда идёт дорога.
    pub fn near(&self, p: Vec3) -> (Vec3, Vec3) {
        self.at(self.along(p), 0.0)
    }

    /// Точка и направление через `s` метров от начала (по кругу), сдвинутая
    /// вправо по ходу на `side` метров.

    pub fn at(&self, s: f32, side: f32) -> (Vec3, Vec3) {
        let n = self.points.len();
        let s = s.rem_euclid(self.length);
        let i = self.along.partition_point(|a| *a <= s).saturating_sub(1);
        let (a, b) = (self.points[i], self.points[(i + 1) % n]);
        let end = if i + 1 < n { self.along[i + 1] } else { self.length };
        let k = (s - self.along[i]) / (end - self.along[i]).max(1e-3);
        // направление плавно меняется между соседними отрезками
        let next = (self.points[(i + 2) % n] - b).normalize_or_zero();
        let prev = (a - self.points[(i + n - 1) % n]).normalize_or_zero();
        let here = (b - a).normalize_or_zero();
        let dir = (prev + here).lerp(here + next, k).normalize_or(Vec3::NEG_Z);
        let right = dir.cross(Vec3::Y).normalize_or_zero();
        (a.lerp(b, k) + right * side, dir)
    }
}

/// Едет по кольцу по времени мира.
#[derive(Component, Debug, Clone, Copy)]
pub struct Traveller {
    pub start: f32,
    pub speed: f32,
    /// Сколько секунд простоял, пропуская кого-то на дороге.
    pub late: f32,
    /// Сколько секунд стоит сейчас и насколько ушёл на встречную, объезжая стоящего.
    pub wait: f32,
    pub aside: f32,
}

/// Кто стоит или едет на дороге: попутчики перед ними притормаживают.
#[derive(Resource, Default, Debug, Clone)]
pub struct Obstacles(pub Vec<Vec3>);

pub fn spawn(commands: &mut Commands, mesh: Handle<Mesh>, mat: MeshMaterial3d<DuskMaterial>, start: f32, speed: f32) {
    let head = |x: f32, y: f32, power: f32, range: f32| {
        (
            PointLight { color: Color::linear_rgb(1.0, 0.74, 0.42), intensity: power * BLENDER_TO_BEVY, range, radius: 0.1, ..default() },
            Transform::from_xyz(x, y, 0.0),
        )
    };
    commands.spawn((
        Name::new("попутчик"),
        Traveller { start, speed, late: 0.0, wait: 0.0, aside: 0.0 },
        Mesh3d(mesh),
        mat,
        Transform::default(),
        // перед модели — +X
        children![head(6.0, 1.6, 420.0, 16.0)],
    ));
}

/// Сколько попутчик ждёт, прежде чем сдать назад, с.
const YIELD: f32 = 8.0;

pub fn drive(w: Res<WorldTime>, road: Option<Res<Road>>, busy: Res<Obstacles>, mut last: Local<f32>, mut q: Query<(&mut Traveller, &mut Transform)>) {
    let dt = (w.t - *last).clamp(0.0, 0.2);
    *last = w.t;
    let Some(road) = road else { return };
    for (mut v, mut t) in &mut q {
        let sign = v.speed.signum();
        let s = v.start + v.speed * (w.t - v.late);
        let lane = |aside: f32| (1.55 - 3.7 * aside) * sign;
        let (p, dir) = road.at(s, lane(v.aside));
        let dir = dir * sign;
        // смотрит вдоль полосы, а не прямо: иначе в повороте ждал бы встречных
        let near = busy.0.iter().any(|o| o.distance_squared(p) < 60.0 * 60.0);
        let taken = |aside: f32, from: i32, to: i32| {
            near && (from..=to).any(|k| {
                let q = road.at(s + sign * k as f32 * 1.5, lane(aside)).0;
                busy.0.iter().any(|o| (*o - q).with_y(0.0).length() < 1.9)
            })
        };
        let round = v.aside > 0.0;
        // объезжает, только если стоят давно и встречная свободна
        let go = if round { taken(0.0, -7, 12) } else { taken(0.0, 1, 11) && v.wait > 3.0 && !taken(1.0, -1, 27) };
        let stop = if go || round { taken(v.aside, 1, 4) } else { taken(0.0, 1, 11) };
        // в узком месте кто-то должен уступить: сдаёт назад и пробует снова
        let back = v.wait > YIELD;
        let stop = stop || back;
        if stop {
            v.late += dt;
            v.wait += dt;
            if back && !taken(v.aside, -5, -1) {
                v.late += dt * 0.3;
            }
            if v.wait > YIELD + 4.0 {
                v.wait = 0.0;
            }
        } else {
            v.wait = 0.0;
        }
        let shift = if stop { 0.0 } else { (if go { 1.0 } else { 0.0 } - v.aside).clamp(-0.5 * dt, 0.5 * dt) };
        v.aside += shift;
        if shift != 0.0 {
            // перестраивается не спеша
            v.late += dt * 0.65;
        }
        let turn = if dt > 0.0 { (3.7 * shift / dt / (v.speed.abs() * 0.5).max(1.0)).atan() * 0.6 } else { 0.0 };
        t.translation = p;
        t.rotation = Quat::from_rotation_y((-dir.z).atan2(dir.x) + turn) * Quat::from_rotation_z(dir.y.asin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// У дома на полосе попутчик ждёт, а потом объезжает его и возвращается.
    #[test]
    fn van_goes_round_a_parked_home() {
        let ring: Vec<Vec3> = (0..90).map(|i| Quat::from_rotation_y(i as f32 * 4f32.to_radians()) * Vec3::X * 90.0).collect();
        let road = Road::new(&ring);
        for speed in [9.0, -7.0f32] {
            let home = |k: f32| road.at(80.0 + k, 1.55 * speed.signum()).0;
            let parked: Vec<Vec3> = [-3.5, 0.0, 3.5].map(home).to_vec();
            let mut app = App::new();
            app.insert_resource(WorldTime { t: 0.0, ..default() }).insert_resource(road.clone()).insert_resource(Obstacles(parked.clone())).add_systems(Update, drive);
            let van = app.world_mut().spawn((Traveller { start: if speed > 0.0 { 20.0 } else { 140.0 }, speed, late: 0.0, wait: 0.0, aside: 0.0 }, Transform::default())).id();
            let (mut close, mut end) = (f32::MAX, Vec3::ZERO);
            for _ in 0..60 * 30 {
                app.world_mut().resource_mut::<WorldTime>().t += 1.0 / 60.0;
                app.update();
                end = app.world().get::<Transform>(van).unwrap().translation;
                close = parked.iter().map(|p| p.distance(end)).fold(close, f32::min);
            }
            let v = app.world().get::<Traveller>(van).unwrap();
            println!("объехал в {close:.1} м, стоял и ехал тише {:.1} с", v.late);
            assert!(close > 2.9, "задел дом: {close}");
            assert!(v.aside == 0.0 && v.late > 3.0 && v.late < 12.0, "не объехал: {v:?}");
        }
    }

    /// Дорога занята целиком: попутчик уступает и отъезжает.
    #[test]
    fn van_backs_off_when_there_is_no_way() {
        let ring: Vec<Vec3> = (0..90).map(|i| Quat::from_rotation_y(i as f32 * 4f32.to_radians()) * Vec3::X * 90.0).collect();
        let road = Road::new(&ring);
        let wall: Vec<Vec3> = [-2.2, 0.0, 1.5].map(|side| road.at(80.0, side).0).to_vec();
        let mut app = App::new();
        app.insert_resource(WorldTime { t: 0.0, ..default() }).insert_resource(road).insert_resource(Obstacles(wall.clone())).add_systems(Update, drive);
        let van = app.world_mut().spawn((Traveller { start: 40.0, speed: 8.0, late: 0.0, wait: 0.0, aside: 0.0 }, Transform::default())).id();
        let mut far = vec![];
        for _ in 0..60 * 14 {
            app.world_mut().resource_mut::<WorldTime>().t += 1.0 / 60.0;
            app.update();
            far.push(app.world().get::<Transform>(van).unwrap().translation.distance(wall[2]));
        }
        assert!(far.iter().all(|d| *d > 12.0) && far[60 * 14 - 1] > far[60 * 9] + 1.0, "{} {}", far[60 * 9], far[60 * 14 - 1]);
    }

    #[test]
    fn lane_takes_over_where_it_is_closer() {
        let r = Road::new(&[Vec3::ZERO, Vec3::X * 10.0, Vec3::new(10.0, 0.0, 10.0), Vec3::Z * 10.0]).with_lane(&[Vec3::ZERO, Vec3::X * -20.0, Vec3::X * -40.0, Vec3::X * -60.0]);
        assert_eq!(r.on_lane(Vec3::new(-41.0, 3.0, 2.0)), Some(2));
        assert_eq!(r.on_lane(Vec3::new(9.0, 0.0, 5.0)), None);
        // едет домой, к кольцу: середина просёлка, носом к кольцу
        let (p, d) = r.back_to(Vec3::new(-41.0, 0.0, 2.0), Vec3::X);
        assert!(p.distance(Vec3::X * -40.0) < 1e-3 && d.distance(Vec3::X) < 1e-3);
    }

    #[test]
    fn ring_is_walked_evenly_and_closes() {
        let r = Road::new(&[Vec3::ZERO, Vec3::X * 10.0, Vec3::new(10.0, 0.0, 10.0), Vec3::Z * 10.0]);
        assert!((r.length - 40.0).abs() < 1e-4);
        assert!(r.at(0.0, 0.0).0.distance(r.at(40.0, 0.0).0) < 1e-3);
        assert!(r.at(15.0, 0.0).0.distance(Vec3::new(10.0, 0.0, 5.0)) < 1e-3);
        // вправо от хода по +X — это +Z
        assert!(r.at(5.0, 2.0).0.z > 1.0);
    }
}
