//! Сцепка: рычаг на задней площадке первого дома. Второй дом подкатывается,
//! опускается мостик, растягивается парусиновая гармошка, двери открываются —
//! и из спальни можно пройти в кухню. Ещё раз — всё в обратном порядке.

use avian3d::prelude::*;
use bevy::prelude::*;
use home_walk::home::{Home, Toggle};
use home_walk::Walker;
use std::f32::consts::FRAC_PI_2;

use crate::noise::ss;
use crate::wagon::*;

/// Сколько длится сцепка, с.
pub const TIME: f32 = 7.0;
/// Длина перехода от стены до стены.
pub const SPAN: f32 = B_NEAR.x - A.x - LONG_B - LONG;
/// Длина мостика.
pub const DECK: f32 = B_NEAR.x - A.x + EDGE_B - EDGE_A;

/// Ход сцепки: 0 — стоят порознь, 1 — один дом.
#[derive(Resource, Default, Debug)]
pub struct Coupling {
    pub t: f32,
    pub goal: f32,
}

impl Coupling {
    /// Насколько второй дом подъехал.
    pub fn rolled(&self) -> f32 {
        ss(0.0, 0.52, self.t)
    }
    /// Мостик: 0 — стоит торчком и закрывает проём, 1 — лежит.
    pub fn deck(&self) -> f32 {
        ss(0.50, 0.68, self.t)
    }
    pub fn canvas(&self) -> f32 {
        ss(0.60, 0.84, self.t)
    }
    pub fn doors(&self) -> f32 {
        ss(0.84, 1.0, self.t)
    }
}

/// Что двигается при сцепке.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// Корпус второго дома.
    Second,
    /// Колесо второго дома, радиус.
    Wheel(f32),
    Deck,
    Canvas,
    /// Дверь прохода; у первого дома или у второго.
    Gate { first: bool },
    Lever,
    Chain,
    /// Огоньки и лампа перехода.
    Lights,
}

/// Столкновения, которые есть, только пока дома порознь или только пока вместе.
#[derive(Component, Clone, Copy)]
pub enum Wall {
    /// Мостик торчком.
    Barrier,
    /// Настил и бока перехода.
    Tunnel,
    /// Закрытая дверь прохода.
    Leaf { first: bool },
}

/// Рычаг, который слушает «E».
#[derive(Component)]
pub struct Handle;

/// Первый дом: от него считаются места.
#[derive(Component)]
pub struct First;

#[derive(Resource, Default)]
pub(crate) struct Ajar([f32; 2]);

/// Второй дом едет ровно, как поезд на стыковке: скорость задаём, физика возит.
pub(crate) fn roll(
    time: Res<Time>,
    mut c: ResMut<Coupling>,
    levers: Query<&Toggle, With<Handle>>,
    first: Query<&Transform, (With<First>, Without<Part>)>,
    people: Query<&Transform, (With<Walker>, Without<Part>, Without<First>)>,
    mut second: Query<(&Part, &Position, &mut LinearVelocity)>,
) {
    let Ok(home) = first.single() else { return };
    c.goal = if levers.iter().any(|t| t.open) { 1.0 } else { 0.0 };
    let dt = time.delta_secs();
    let next = c.t + (c.goal - c.t).clamp(-dt / TIME, dt / TIME);
    // между домами кто-то стоит: ждём, пока отойдёт
    let gap = EDGE_A..(B_AWAY.x - A.x + EDGE_B);
    let busy = people.iter().any(|p| {
        let q = p.translation - home.translation;
        gap.contains(&q.x) && q.z.abs() < WIDE + 0.3 && q.y < 3.6
    });
    if !(busy && next < 0.86) {
        c.t = next;
    }
    let x = home.translation.x - A.x + B_AWAY.x + (B_NEAR.x - B_AWAY.x) * c.rolled();
    for (p, at, mut v) in &mut second {
        if *p == Part::Second {
            v.0 = Vec3::X * ((x - at.0.x) / dt.max(1e-4)).clamp(-3.0, 3.0);
        }
    }
}

#[allow(clippy::type_complexity)]
pub(crate) fn pose(
    time: Res<Time>,
    c: Res<Coupling>,
    mut ajar: ResMut<Ajar>,
    first: Query<&GlobalTransform, With<First>>,
    people: Query<&GlobalTransform, With<Walker>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
    mut lamps: Query<(&Part, &mut PointLight)>,
    walls: Query<(Entity, &Wall, Has<ColliderDisabled>)>,
    mut homes: Query<&mut Home, With<First>>,
    mut commands: Commands,
) {
    let Ok(home) = first.single() else { return };
    let home = home.translation();
    let bx = A.x + (B_AWAY.x - A.x) + (B_NEAR.x - B_AWAY.x) * c.rolled() - A.x;
    // двери прохода открываются сами: сцепили — настежь, порознь — перед носом
    let near = |x: f32| people.iter().any(|p| {
        let q = p.translation() - home - Vec3::new(x, FLOOR + 1.0, 0.0);
        q.x.abs() < 1.35 && q.z.abs() < 0.95 && q.y.abs() < 0.9
    });
    let gates = [LONG, bx - LONG_B];
    let k = 1.0 - (-time.delta_secs() * 4.0).exp();
    for i in 0..2 {
        let goal = if near(gates[i]) { 1.0 } else { c.doors() };
        ajar.0[i] += (goal - ajar.0[i]) * k;
    }
    for (p, mut t, mut vis) in &mut parts {
        match p {
            Part::Second => {}
            Part::Wheel(r) => t.rotation = Quat::from_rotation_z(-(bx - (B_AWAY.x - A.x)) / r),
            Part::Deck => t.rotation = Quat::from_rotation_z(1.50 * (1.0 - c.deck())),
            Part::Canvas => t.scale.x = (0.30 + (SPAN - 0.30) * c.canvas()) * 1.0,
            Part::Gate { first } => {
                let a = ajar.0[!*first as usize];
                // первая уходит в спальню, вторая — в кухню
                t.rotation = Quat::from_rotation_y(if *first { -1.62 * a } else { 1.62 * a });
            }
            Part::Lever => t.rotation = Quat::from_rotation_z(0.55 - 1.1 * ss(0.0, 0.10, c.t.max(c.goal * 0.02))),
            Part::Chain => {
                t.scale.x = bx + EDGE_B - EDGE_A;
                vis.set_if_neq(if c.rolled() > 0.6 { Visibility::Inherited } else { Visibility::Hidden });
            }
            Part::Lights => {
                vis.set_if_neq(if c.canvas() > 0.9 { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
    for (p, mut l) in &mut lamps {
        if *p == Part::Lights {
            l.intensity = 7_000.0 * c.canvas();
        }
    }
    for (e, w, off) in &walls {
        let on = match w {
            Wall::Barrier => c.deck() < 0.98,
            Wall::Tunnel => c.deck() >= 0.98,
            Wall::Leaf { first } => ajar.0[!*first as usize] < 0.25,
        };
        if on && off {
            commands.entity(e).remove::<ColliderDisabled>();
        } else if !on && !off {
            commands.entity(e).insert(ColliderDisabled);
        }
    }
    // переход — тоже комната: в нём смотрим глазами героя
    let joined = c.canvas() > 0.95;
    for mut h in &mut homes {
        if joined != (h.0.room.len() > 1) {
            h.0.room.truncate(1);
            if joined {
                h.0.room.push(((LONG + SPAN / 2.0, FLOOR + 1.2, 0.0), (SPAN + 0.3, 2.6, 1.3)));
            }
        }
    }
}

/// Полотно двери прохода в координатах дома, у стены `x`.
pub fn leaf_box(x: f32) -> (Vec3, Vec3) {
    (Vec3::new(x, FLOOR + 1.0, 0.0), Vec3::new(0.08, 2.0, GATE.width()))
}

/// Мостик торчком, настил и бока перехода в координатах первого дома.
pub fn walls() -> [(Wall, Vec3, Vec3); 5] {
    let mid = LONG + SPAN / 2.0;
    [
        (Wall::Barrier, Vec3::new(EDGE_A + 0.04, FLOOR + 0.5, 0.0), Vec3::new(0.08, 1.0, 1.25)),
        (Wall::Tunnel, Vec3::new(EDGE_A + DECK / 2.0, FLOOR - 0.05, 0.0), Vec3::new(DECK + 0.1, 0.1, 1.2)),
        (Wall::Tunnel, Vec3::new(mid, FLOOR + 1.0, 0.70), Vec3::new(SPAN, 2.0, 0.08)),
        (Wall::Tunnel, Vec3::new(mid, FLOOR + 1.0, -0.70), Vec3::new(SPAN, 2.0, 0.08)),
        (Wall::Tunnel, Vec3::new(mid, FLOOR + 2.4, 0.0), Vec3::new(SPAN, 0.08, 1.4)),
    ]
}

/// Поворот двери второго дома: полотно зеркально первой.
pub const TURN: f32 = FRAC_PI_2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_each_other() {
        let mut c = Coupling::default();
        assert_eq!((c.rolled(), c.deck(), c.canvas(), c.doors()), (0.0, 0.0, 0.0, 0.0));
        c.t = 0.5;
        assert!(c.rolled() > 0.98 && c.deck() == 0.0);
        c.t = 1.0;
        assert_eq!((c.rolled(), c.deck(), c.canvas(), c.doors()), (1.0, 1.0, 1.0, 1.0));
    }

    #[test]
    fn deck_reaches_the_second_house() {
        assert!((0.8..1.3).contains(&DECK), "{DECK}");
        assert!((SPAN - DECK - (EDGE_A - LONG) - (-EDGE_B - LONG_B)).abs() < 1e-4);
    }
}
