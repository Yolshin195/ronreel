//! Сцепка: две машины с рулём едут одним караваном.
//!
//! У каждой машины может быть крюк сзади и дышло спереди. [`couple`] вешает
//! дышло задней на крюк передней: сперва лебёдка подтягивает заднюю, потом
//! сцепка защёлкивается и держит как шар. Рулит передняя; у задней руль и
//! педали отключены: колёса сами смотрят на крюк, тормозит она вместе с
//! передней, а мотором немного помогает. [`uncouple`] — в любой момент.
//!
//! За задней можно прицепить следующую: караван — это цепочка [`Towed`].

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::{Driver, Vehicle};

/// Высота шара над дорогой.
pub const BALL: f32 = 0.62;
/// Быстрее этого лебёдка не тянет, м/с.
const PULL: f32 = 0.9;
/// Ближе этого сцепка защёлкивается.
const SNAP: f32 = 0.12;
/// Больше этого угла между домами сцепка не даст, рад.
pub const FOLD: f32 = 1.25;
/// С прицепом руль поворачивают не круче, иначе караван сложится, рад: на ходу
/// и ползком, когда надо протиснуться в крутой поворот.
pub const TOW_STEER: (f32, f32) = (0.33, 0.52);

/// Машину тянет другая.
#[derive(Component, Debug, Clone, Copy)]
pub struct Towed {
    pub by: Entity,
    /// Соединение в физике: есть, только пока обе машины на ходу.
    pub joint: Option<Entity>,
    /// Крюк в координатах передней и дышло в координатах этой.
    pub hook: Vec3,
    pub bar: Vec3,
    pub state: Tow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tow {
    /// Лебёдка: осталось столько метров, и сколько секунд нет движения.
    Winch { left: f32, stuck: f32, pace: f32 },
    /// Защёлкнута.
    Tight,
}

impl Towed {
    pub fn tight(&self) -> bool {
        self.state == Tow::Tight
    }
}

/// Задний дом не дотянулся: что-то мешает.
#[derive(Message, Debug, Clone, Copy)]
pub struct WinchGaveUp(pub Entity);

/// Защёлкнулось.
#[derive(Message, Debug, Clone, Copy)]
pub struct Coupled {
    pub front: Entity,
    pub rear: Entity,
}

/// Машину сейчас поставят намертво: сцепку с неё на время снимают.
///
/// Физика не умеет держать соединение между двумя неподвижными телами, поэтому
/// само соединение живёт, только пока едут обе машины, а [`Towed`] — всегда.
#[derive(Component, Debug, Default)]
pub struct Resting;

/// Прицепить `rear` к `front`: место крюка у передней и дышла у задней — в
/// координатах своей машины. Обе должны быть на ходу, пока лебёдка тянет.
pub fn couple(commands: &mut Commands, front: (Entity, &Transform, Vec3), rear: (Entity, &Transform, Vec3)) {
    let left = front.1.transform_point(front.2).distance(rear.1.transform_point(rear.2));
    commands.entity(rear.0).insert(Towed { by: front.0, joint: None, hook: front.2, bar: rear.2, state: Tow::Winch { left, stuck: 0.0, pace: 0.0 } });
}

/// Отцепить. Дома остаются где стояли, задний сам встаёт на ручник.
pub fn uncouple(commands: &mut Commands, rear: Entity, tow: &Towed) {
    if let Some(j) = tow.joint {
        commands.entity(j).try_despawn();
    }
    commands.entity(rear).remove::<Towed>();
}

/// Лебёдка подтягивает, у шара защёлкивает.
pub(crate) fn winch(
    mut commands: Commands,
    time: Res<Time>,
    mut towed: Query<(Entity, &mut Towed)>,
    at: Query<(&Position, &Rotation, &RigidBody, Has<Resting>)>,
    mut ropes: Query<&mut DistanceJoint>,
    mut done: MessageWriter<Coupled>,
    mut fail: MessageWriter<WinchGaveUp>,
) {
    let dt = time.delta_secs();
    for (rear, mut t) in &mut towed {
        let (Ok(a), Ok(b)) = (at.get(t.by), at.get(rear)) else {
            // передней больше нет
            uncouple(&mut commands, rear, &t);
            continue;
        };
        let moving = a.2.is_dynamic() && b.2.is_dynamic() && !a.3 && !b.3;
        let Some(joint) = t.joint else {
            if moving {
                let j = match t.state {
                    Tow::Winch { left, .. } => commands.spawn((
                        Name::new("лебёдка"),
                        DistanceJoint::new(t.by, rear).with_local_anchor1(t.hook).with_local_anchor2(t.bar).with_limits(0.0, left + 0.05),
                        JointCollisionDisabled,
                    )),
                    Tow::Tight => commands.spawn((
                        Name::new("сцепка"),
                        // ось Y: предел считается по поперечным осям домов, то есть по повороту и крену
                        SphericalJoint::new(t.by, rear).with_twist_axis(Vec3::Y).with_swing_limits(-FOLD, FOLD).with_local_anchor1(t.hook).with_local_anchor2(t.bar),
                        JointDamping { linear: 0.0, angular: 0.6 },
                        JointCollisionDisabled,
                    )),
                }
                .id();
                t.joint = Some(j);
            }
            continue;
        };
        if !moving {
            commands.entity(joint).try_despawn();
            t.joint = None;
            continue;
        }
        let Tow::Winch { left, stuck, pace } = t.state else { continue };
        let gap = (a.0.0 + a.1 * t.hook).distance(b.0.0 + b.1 * t.bar);
        if gap < SNAP {
            // шар наденется на следующем шаге
            commands.entity(joint).try_despawn();
            t.joint = None;
            t.state = Tow::Tight;
            done.write(Coupled { front: t.by, rear });
            continue;
        }
        // трогает плавно, у крюка притормаживает; верёвка короче не раньше, чем дом подъехал
        let pace = (pace + 0.4 * dt).min(PULL).min(0.25 + gap * 0.6);
        let shorter = (left - pace * dt).max(gap - 0.25).max(0.0);
        let stuck = if gap < left + 0.6 && shorter < left { (stuck - dt).max(0.0) } else { stuck + dt };
        if let Ok(mut j) = ropes.get_mut(joint) {
            j.limits.max = shorter;
        }
        if stuck > 4.0 {
            uncouple(&mut commands, rear, &t);
            fail.write(WinchGaveUp(rear));
            continue;
        }
        t.state = Tow::Winch { left: shorter, stuck, pace };
    }
}

/// Что передняя велит задней.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Lead {
    pub pos: Vec3,
    pub rot: Quat,
    pub throttle: f32,
    pub braking: f32,
    pub handbrake: bool,
}

/// Весь караван от `first` назад.
pub fn train<'a>(first: Entity, towed: impl Iterator<Item = (Entity, &'a Towed)> + Clone) -> Vec<Entity> {
    let mut all = vec![first];
    while let Some((e, _)) = towed.clone().find(|(e, t)| t.by == *all.last().unwrap() && !all.contains(e)) {
        all.push(e);
    }
    all
}

/// Кто в этом караване рулит.
pub fn leader(mut e: Entity, towed: &Query<&Towed>) -> Entity {
    for _ in 0..16 {
        match towed.get(e) {
            Ok(t) => e = t.by,
            Err(_) => break,
        }
    }
    e
}

/// Под управлением: водитель есть у него или у того, кто тянет.
pub(crate) fn driven(mut e: Entity, towed: &Query<&Towed>, drivers: &Query<(), With<Driver>>) -> bool {
    for _ in 0..16 {
        if drivers.contains(e) {
            return true;
        }
        match towed.get(e) {
            Ok(t) if t.tight() => e = t.by,
            _ => return false,
        }
    }
    false
}

/// Сколько весит караван, кг.
pub fn weight(all: &[Entity], cars: &Query<&Vehicle>) -> f32 {
    all.iter().filter_map(|e| cars.get(*e).ok()).map(|v| v.spec.mass).sum()
}
