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
}

impl Road {
    pub fn new(points: &[Vec3]) -> Self {
        let mut total = vec![0.0];
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            total.push(total.last().unwrap() + a.distance(*b));
        }
        let length = total.pop().unwrap_or(0.0);
        Self { points: points.to_vec(), along: total, length }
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
        Traveller { start, speed, late: 0.0 },
        Mesh3d(mesh),
        mat,
        Transform::default(),
        // перед модели — +X
        children![head(6.0, 1.6, 420.0, 16.0)],
    ));
}

pub fn drive(w: Res<WorldTime>, road: Option<Res<Road>>, busy: Res<Obstacles>, mut last: Local<f32>, mut q: Query<(&mut Traveller, &mut Transform)>) {
    let dt = (w.t - *last).clamp(0.0, 0.2);
    *last = w.t;
    let Some(road) = road else { return };
    for (mut v, mut t) in &mut q {
        let (p, dir) = road.at(v.start + v.speed * (w.t - v.late), 1.55 * v.speed.signum());
        let dir = dir * v.speed.signum();
        let ahead = |o: &Vec3| {
            let d = *o - p;
            let far = d.dot(dir);
            far > 0.0 && far < 17.0 && d.cross(dir).length() < 1.9
        };
        if busy.0.iter().any(ahead) {
            v.late += dt;
        }
        t.translation = p;
        t.rotation = Quat::from_rotation_y((-dir.z).atan2(dir.x)) * Quat::from_rotation_z(dir.y.asin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
