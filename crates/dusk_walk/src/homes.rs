//! Дома на колёсах, которые стоят на карте: включённые фары, открытая дверь,
//! тент, выдвинутый не до конца, как на заставке, дым из трубы.

use bevy::prelude::*;
use dusk_world::DuskAssets;
use home_walk::home::{Home, Loading};
use home_walk::physics::Door;

/// Дом, поставленный как на заставке.
const POSED: &str = "bus_glade";

pub struct MapHomesPlugin;

impl Plugin for MapHomesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (headlights, chimneys, short_awning, open_doors.run_if(|l: Res<Loading>| l.done())));
    }
}

fn headlights(mut commands: Commands, new: Query<(Entity, &Name), Added<Name>>) {
    for (e, n) in &new {
        if n.as_str() == "headlight_l" || n.as_str() == "headlight_r" {
            commands.spawn((
                SpotLight {
                    color: Color::linear_rgb(1.0, 0.8, 0.5),
                    intensity: 520.0 * dusk_world::BLENDER_TO_BEVY,
                    range: 26.0,
                    radius: 0.08,
                    outer_angle: 0.5,
                    inner_angle: 0.15,
                    ..default()
                },
                Transform::from_xyz(0.15, 0.0, 0.0).looking_to(Vec3::new(5.0, -0.72, 0.0), Vec3::Y),
                ChildOf(e),
            ));
        }
    }
}

/// Узел `smoke_point` дымит, пока дом стоит и пока едет.
fn chimneys(mut commands: Commands, new: Query<(Entity, &Name), Added<Name>>, wait: Query<Entity, With<Cold>>, assets: Option<Res<DuskAssets>>, mut meshes: ResMut<Assets<Mesh>>) {
    for (e, _) in new.iter().filter(|(_, n)| n.as_str() == "smoke_point") {
        commands.entity(e).insert(Cold);
    }
    let Some(assets) = assets else { return };
    for e in &wait {
        let smoke = assets.smoke(&mut meshes);
        commands.entity(e).remove::<Cold>().with_child((smoke, Transform::from_scale(Vec3::new(0.42, 3.4, 0.42))));
    }
}

/// Труба ещё без дыма: материал мира не готов.
#[derive(Component)]
struct Cold;

/// Корень дома, в котором лежит деталь.
fn home_of<'a>(mut e: Entity, parents: &Query<&ChildOf>, homes: &'a Query<&Home>) -> Option<&'a Home> {
    loop {
        if let Ok(h) = homes.get(e) {
            return Some(h);
        }
        e = parents.get(e).ok()?.parent();
    }
}

fn short_awning(new: Query<(Entity, &Name), Added<Name>>, parents: Query<&ChildOf>, homes: Query<&Home>, mut q: Query<&mut Transform>) {
    for (e, n) in &new {
        if n.as_str() != "awning_open" || home_of(e, &parents, &homes).is_none_or(|h| h.0.name != POSED) {
            continue;
        }
        if let Ok(mut t) = q.get_mut(e) {
            // задний край на месте, передний отодвинут: видны окна
            t.translation.x = -1.704 + 0.52 * t.translation.x;
            t.scale.x = 0.52;
        }
    }
}

/// Входная дверь открыта с самого начала.
fn open_doors(mut doors: Query<(&Name, &mut Door)>, homes: Query<&Home>, parents: Query<&ChildOf>, spots: Query<(Entity, &home_walk::home::Spot)>, mut done: Local<bool>) {
    if *done {
        return;
    }
    *done = true;
    for (e, s) in &spots {
        let home_walk::home::Spot::Door(d) = s else { continue };
        if home_of(e, &parents, &homes).is_none_or(|h| h.0.name != POSED) {
            continue;
        }
        if let Ok((name, mut door)) = doors.get_mut(*d)
            && name.as_str() == "door:дверь"
        {
            door.open = true;
        }
    }
}
