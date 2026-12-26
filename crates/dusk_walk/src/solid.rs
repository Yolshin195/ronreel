//! Твёрдый мир вокруг персонажей. Столкновения есть только у квадратов карты
//! рядом с каждым: девять из девяноста девяти. Отошёл — дальние убираются.
//!
//! Земля, дорога и постройки твёрдые ровно по своей форме (по сетке модели),
//! деревья — по стволу, трава и кусты не мешают.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use dusk_world::{Chunk, Piece};
use home_walk::home::LooseItem;
use home_walk::physics::{ground, Layer};
use home_walk::{Player, Walker};
use std::collections::HashMap;

use crate::{loaded, Walk, WalkReady};

/// Сторона квадрата, м.
const SIDE: f32 = 64.0;

/// Столкновения квадрата `(i, j)`.
#[derive(Component)]
struct Solid(i32, i32);

/// Готовые формы по имени модели.
#[derive(Resource, Default)]
struct Shapes(HashMap<String, Option<Collider>>);

pub struct SolidPlugin;

impl Plugin for SolidPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shapes>().add_systems(Update, (borders, (stream.run_if(loaded), rest_far_things).chain()));
    }
}

pub fn chunk_at(p: Vec3) -> (i32, i32) {
    ((p.x / SIDE).floor() as i32, (-p.z / SIDE).floor() as i32)
}

fn stream(
    mut commands: Commands,
    walk: Option<Res<Walk>>,
    mut shapes: ResMut<Shapes>,
    meshes: Res<Assets<Mesh>>,
    people: Query<(Entity, &Transform, &Walker, Has<Player>, Has<RigidBodyDisabled>)>,
    chunks: Query<(&Chunk, &Children)>,
    parts: Query<(&Name, &Mesh3d), Without<Piece>>,
    pieces: Query<(&Piece, &Mesh3d, &Transform, Option<&VisibilityRange>), Without<Walker>>,
    solids: Query<(Entity, &Solid)>,
    mut ready: ResMut<WalkReady>,
) {
    let Some(walk) = walk else { return };
    // человек первый: ему ждать землю хуже всего
    let mut at: Vec<_> = people.iter().map(|(e, t, w, me, off)| (e, chunk_at(t.translation), w.seat.is_some(), me, off)).collect();
    at.sort_by_key(|a| !a.3);
    let far = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
    for (e, s) in &solids {
        if at.iter().all(|p| far(p.1, (s.0, s.1)) > 2) {
            commands.entity(e).despawn();
        }
    }
    // не больше одного квадрата за кадр: без рывков на ходу
    let mut missing = None;
    for (e, here, seated, me, off) in at {
        let need = chunks
            .iter()
            .filter(|(c, _)| far(here, (c.0, c.1)) <= 1 && !solids.iter().any(|(_, s)| (s.0, s.1) == (c.0, c.1)))
            .min_by_key(|(c, _)| (c.0 - here.0).abs() + (c.1 - here.1).abs());
        if need.is_none() {
            if me && !ready.0 {
                ready.0 = true;
            }
            if off && !seated {
                commands.entity(e).remove::<RigidBodyDisabled>();
            }
        }
        missing = missing.or(need);
    }
    let Some((c, children)) = missing else { return };
    let root = commands.spawn((Name::new(format!("твёрдое {} {}", c.0, c.1)), Solid(c.0, c.1), Transform::default())).id();
    let mid = Vec3::new((c.0 as f32 + 0.5) * SIDE, walk.0.water - 0.5, -(c.1 as f32 + 0.5) * SIDE);
    commands.spawn((ground(Collider::cuboid(SIDE, 1.0, SIDE)), Transform::from_translation(mid), ChildOf(root)));
    for e in children.iter() {
        if let Ok((name, mesh)) = parts.get(e) {
            if ["ground", "road", "meadow", "plaza", "stones"].contains(&name.as_str())
                && let Some(c) = meshes.get(mesh).and_then(mesh_shape)
            {
                commands.spawn((ground(c), Transform::default(), ChildOf(root)));
            }
        } else if let Ok((piece, mesh, t, range)) = pieces.get(e) {
            // из ступеней подробности берём ближнюю
            if range.is_some_and(|r| r.start_margin.start > 0.0) {
                continue;
            }
            let (shape, lift) = match shape(&piece.0) {
                Shape::None => continue,
                Shape::Trunk(r, h) => (Some(Collider::cylinder(r, h)), h / 2.0),
                Shape::Mesh => (
                    shapes.0.entry(piece.0.clone()).or_insert_with(|| meshes.get(mesh).and_then(mesh_shape)).clone(),
                    0.0,
                ),
            };
            let Some(shape) = shape else { continue };
            let t = t.mul_transform(Transform::from_xyz(0.0, lift, 0.0));
            commands.spawn((ground(shape), t, ChildOf(root)));
        }
    }
}

/// Твёрдая форма по сетке. Сетки мира плоские и без общих вершин, поэтому
/// одинаковые точки сначала склеиваем.
fn mesh_shape(mesh: &Mesh) -> Option<Collider> {
    let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let mut seen: HashMap<[i32; 3], u32> = HashMap::new();
    let mut points = Vec::new();
    let ids: Vec<u32> = p
        .iter()
        .map(|v| {
            *seen.entry(v.map(|x| (x * 1000.0).round() as i32)).or_insert_with(|| {
                points.push(Vec3::from(*v));
                points.len() as u32 - 1
            })
        })
        .collect();
    let order: Vec<u32> = match mesh.indices() {
        Some(i) => i.iter().map(|k| ids[k as usize]).collect(),
        None => ids,
    };
    let faces: Vec<[u32; 3]> = order.as_chunks::<3>().0.iter().copied().filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
    (!faces.is_empty()).then(|| Collider::trimesh(points, faces))
}

enum Shape {
    None,
    /// Ствол: радиус и высота в долях размера дерева.
    Trunk(f32, f32),
    Mesh,
}

fn shape(name: &str) -> Shape {
    match name {
        "fir" => Shape::Trunk(0.07, 0.6),
        "oak" | "aut" | "pink" => Shape::Trunk(0.05, 0.6),
        "bush" | "bird" | "traveller" | "mill_blades" => Shape::None,
        n if n.starts_with("tuft") => Shape::None,
        _ => Shape::Mesh,
    }
}

/// Край обрыва и границы карты.
fn borders(mut commands: Commands, walk: Option<Res<Walk>>, mut done: Local<bool>) {
    let Some(w) = walk else { return };
    if *done {
        return;
    }
    *done = true;
    // край обрыва держит только пешего: автобус на поляне нависает над ним мордой
    let on_foot = CollisionLayers::new(Layer::Door, [Layer::Player]);
    let mut wall = |a: Vec3, b: Vec3, h: f32, layers: CollisionLayers| {
        let d = b - a;
        let t = Transform::from_translation((a + b) / 2.0 + Vec3::Y * (h / 2.0 - 1.0)).with_rotation(Quat::from_rotation_y((-d.z).atan2(d.x)));
        let shape = Collider::cuboid(d.with_y(0.0).length() + 0.1, h + d.y.abs(), 0.2);
        commands.spawn((Name::new("край"), RigidBody::Static, shape, layers, t));
    };
    for line in &w.0.edges {
        for p in line.windows(2) {
            wall(p[0], p[1], 4.0, on_foot);
        }
    }
    // край карты: стенки по сторонам крайних квадратов, на три метра внутрь
    const IN: f32 = 3.0;
    for &(i, j) in &w.0.squares {
        let c = |a: f32, b: f32| Vec3::new((i as f32 + a) * SIDE, -80.0, -(j as f32 + b) * SIDE);
        let sides = [(-1, 0, (0.0, 0.0), (0.0, 1.0), Vec3::X), (1, 0, (1.0, 0.0), (1.0, 1.0), Vec3::NEG_X), (0, -1, (0.0, 0.0), (1.0, 0.0), Vec3::NEG_Z), (0, 1, (0.0, 1.0), (1.0, 1.0), Vec3::Z)];
        for (di, dj, a, b, inward) in sides {
            if !w.0.squares.contains(&(i + di, j + dj)) {
                let (a, b) = (c(a.0, a.1) + inward * IN, c(b.0, b.1) + inward * IN);
                let d = (b - a).normalize() * IN;
                wall(a - d, b + d, 260.0, Layer::World.group());
            }
        }
    }
    if !w.0.squares.is_empty() {
        return;
    }
    let (x0, x1, z0, z1) = w.0.limits;
    let c = |x, z| Vec3::new(x, -80.0, z);
    for (a, b) in [(c(x0, z0), c(x1, z0)), (c(x1, z0), c(x1, z1)), (c(x1, z1), c(x0, z1)), (c(x0, z1), c(x0, z0))] {
        wall(a, b, 260.0, Layer::World.group());
    }
}

/// Вещи, под которыми нет твёрдой земли, замирают, а не падают сквозь карту.
fn rest_far_things(
    mut commands: Commands,
    solids: Query<&Solid>,
    things: Query<(Entity, &Transform, Has<RigidBodyDisabled>), (With<LooseItem>, Without<crate::drive::Carried>)>,
) {
    for (e, t, off) in &things {
        let c = chunk_at(t.translation);
        let held = solids.iter().any(|s| (s.0, s.1) == c);
        if held && off {
            commands.entity(e).remove::<RigidBodyDisabled>();
        } else if !held && !off {
            commands.entity(e).insert(RigidBodyDisabled);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_mesh_becomes_solid() {
        // как после glTF без нормалей: у каждой грани свои вершины, номеров нет
        let m = Mesh::from(Cuboid::new(2.0, 1.0, 2.0)).with_duplicated_vertices();
        assert!(m.indices().is_none());
        let c = mesh_shape(&m).expect("форма есть");
        assert_eq!(c.shape().as_trimesh().unwrap().vertices().len(), 8);
    }
}
