//! Машина под домом: двери кабины, съёмные детали и числа для езды
//! (`assets/homes/vehicles/<имя>.ron`). Езду делает другой модуль: он берёт
//! компонент [`Vehicle`] у дома — там колёса, масса, простые формы.

use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use home_walk::data::{DoorDef, V3};
use home_walk::home::{v, Home, Reach, Shell, Spawner, Spot};
use home_walk::physics::Door;
use home_walk::player::{Player, FLOAT};
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

/// Дальше этого — упрощённая модель, метры.
pub const FAR: f32 = 60.0;
/// Дальше этого не видно обстановки.
pub const INSIDE: f32 = 40.0;

#[derive(Component, Deserialize, Clone, Debug)]
pub struct VehicleDef {
    pub title: String,
    pub about: String,
    /// Модель издали: `homes/shells/<lod>.glb`.
    pub lod: String,
    /// Килограммы и центр масс (оценка).
    pub mass: f32,
    pub center: V3,
    /// Наибольший поворот передних колёс, градусы.
    pub max_steer: f32,
    pub wheels: Vec<WheelDef>,
    /// Простые коробки кузова для езды: центр и полный размер.
    pub shapes: Vec<(V3, V3)>,
    pub driver_eye: V3,
    pub cab: Vec<CabDoor>,
    /// Узлы, которые можно снять.
    pub removable: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct WheelDef {
    /// Узел в модели: катится вокруг своей Z, поворачивает вокруг Y.
    pub node: String,
    pub at: V3,
    pub radius: f32,
    pub width: f32,
    pub steer: bool,
}

/// Дверь кабины и место за ней: сесть можно, только когда она открыта.
#[derive(Deserialize, Clone, Debug)]
pub struct CabDoor {
    pub door: DoorDef,
    /// Ключ места (`SeatDef::key`), пусто — просто дверь.
    pub seat: String,
}

/// Машина в мире, рядом с `Home`.
#[derive(Component)]
pub struct Vehicle {
    pub def: VehicleDef,
    /// Съёмное снято.
    pub bare: bool,
    /// Найденные узлы съёмных деталей.
    pub parts: Vec<Entity>,
}

/// Это место открывается дверью.
#[derive(Component)]
struct Behind {
    door: Entity,
    reach: f32,
}

/// Место ещё не привязано: ключ и дверь.
#[derive(Component)]
struct CabSeat(Vec<(String, Entity)>);

/// Всё под этой сущностью видно только с такого расстояния (от и до).
#[derive(Component, Clone, Copy)]
pub struct ShowRange(pub f32, pub f32);

pub struct VehiclePlugin;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (toggle_parts, link_seats, guard_seats).chain()).add_observer(find_parts);
    }
}

/// Добавить дому всё, что касается машины.
pub(crate) fn equip(commands: &mut Commands, s: &mut Spawner, body: Entity, tf: Transform, def: VehicleDef) {
    let mut seats = vec![];
    for c in &def.cab {
        let door = s.door(commands, body, tf, &c.door);
        // подсказка едет вместе с полотном, чтобы не спорить с сиденьем
        commands.spawn((Spot::Door(door), Reach(1.7), Transform::from_translation(v(c.door.leaf)), ChildOf(door)));
        if !c.seat.is_empty() {
            seats.push((c.seat.clone(), door));
        }
    }
    commands.entity(body).insert((Vehicle { def, bare: false, parts: vec![] }, CabSeat(seats), ShowRange(0.0, INSIDE)));
}

fn link_seats(mut commands: Commands, homes: Query<(Entity, &CabSeat, &Children)>, spots: Query<(&Spot, &Reach)>) {
    for (home, cab, children) in &homes {
        for c in children.iter() {
            if let Ok((Spot::Seat(s), reach)) = spots.get(c)
                && let Some((_, door)) = cab.0.iter().find(|(k, _)| *k == s.key)
            {
                commands.entity(c).insert(Behind { door: *door, reach: reach.0 });
            }
        }
        commands.entity(home).remove::<CabSeat>();
    }
}

/// За закрытой дверью места нет: убираем `Reach`, и к нему не подойти.
fn guard_seats(mut commands: Commands, seats: Query<(Entity, &Behind, Has<Reach>)>, doors: Query<&Door>) {
    for (e, b, on) in &seats {
        let open = doors.get(b.door).is_ok_and(|d| d.open);
        if open && !on {
            commands.entity(e).insert(Reach(b.reach));
        } else if !open && on {
            commands.entity(e).remove::<Reach>();
        }
    }
}

fn find_parts(ready: On<WorldInstanceReady>, shells: Query<&Shell>, children: Query<&Children>, names: Query<&Name>, mut cars: Query<&mut Vehicle>) {
    let Ok(shell) = shells.get(ready.entity) else { return };
    let Ok(mut car) = cars.get_mut(shell.0) else { return };
    for e in children.iter_descendants(ready.entity) {
        if names.get(e).is_ok_and(|n| car.def.removable.iter().any(|r| r == n.as_str())) {
            car.parts.push(e);
        }
    }
}

/// Машина, у которой стоит герой.
pub fn nearest<'a>(feet: Vec3, cars: impl Iterator<Item = (Entity, &'a GlobalTransform)>) -> Option<Entity> {
    cars.map(|(e, g)| {
        // расстояние до осевой линии машины, а не до её середины
        let p = g.affine().inverse().transform_point3(feet);
        (e, Vec2::new((p.x.abs() - 3.6).max(0.0), p.z).length())
    })
    .filter(|(_, d)| *d < 5.5)
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .map(|(e, _)| e)
}

/// U — снять и поставить обратно всё съёмное у ближайшей машины.
fn toggle_parts(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    player: Query<&Transform, With<Player>>,
    mut cars: Query<(Entity, &GlobalTransform, &mut Vehicle), With<Home>>,
    mut nodes: Query<&mut Visibility>,
) {
    if !keys.is_some_and(|k| k.just_pressed(KeyCode::KeyU)) {
        return;
    }
    let Ok(p) = player.single() else { return };
    let Some(e) = nearest(p.translation - Vec3::Y * FLOAT, cars.iter().map(|(e, g, _)| (e, g))) else { return };
    let Ok((_, _, mut car)) = cars.get_mut(e) else { return };
    car.bare = !car.bare;
    for part in &car.parts {
        if let Ok(mut vis) = nodes.get_mut(*part) {
            *vis = if car.bare { Visibility::Hidden } else { Visibility::Inherited };
        }
    }
}

/// Дальность показа для сеток под [`ShowRange`].
pub struct RangePlugin;

impl Plugin for RangePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, set_ranges).add_systems(Update, shells_far);
    }
}

fn shells_far(mut commands: Commands, new: Query<(Entity, &Shell), Without<ShowRange>>, cars: Query<(), With<Vehicle>>) {
    for (e, s) in &new {
        if cars.contains(s.0) {
            commands.entity(e).insert(ShowRange(0.0, FAR));
        }
    }
}

fn set_ranges(
    mut commands: Commands,
    new: Query<Entity, Added<Mesh3d>>,
    parents: Query<&ChildOf>,
    ranges: Query<&ShowRange>,
    doors: Query<(), With<Door>>,
) {
    for e in &new {
        let up = parents.iter_ancestors(e);
        // двери висят отдельно от кузова, но живут по его правилу
        let found = up.filter_map(|a| ranges.get(a).ok().copied().or(doors.contains(a).then_some(ShowRange(0.0, FAR)))).next();
        if let Some(ShowRange(a, b)) = found {
            let (a, b) = (if a > 0.0 { a..a + 1.0 } else { 0.0..0.0 }, if b < f32::MAX { b..b + 1.0 } else { 1e6..1e6 });
            commands.entity(e).insert(VisibilityRange { start_margin: a, end_margin: b, use_aabb: false });
        }
    }
}
