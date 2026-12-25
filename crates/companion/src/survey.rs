//! Откуда берётся сетка проходов: земля, постройки и деревья всей карты один
//! раз после загрузки, а всё, что может сдвинуться, — перед каждым путём.

use avian3d::prelude::*;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use dusk_walk::Walk;
use dusk_world::{Chunk, Piece, WorldReady};
use home_walk::home::Home;
use home_walk::physics::Layer;
use home_walk::Walker;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

use crate::grid::{Block, Grid, Survey, Tri};

/// Готовая сетка карты.
#[derive(Resource, Clone)]
pub struct Ways(pub Arc<Grid>);

#[derive(Resource)]
pub struct Drawing(Mutex<Receiver<Grid>>);

fn triangles(mesh: &Mesh, t: &Transform, out: &mut Vec<Tri>) {
    let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return };
    let at = |i: usize| t.transform_point(Vec3::from(p[i]));
    match mesh.indices() {
        Some(ix) => {
            let ix: Vec<usize> = ix.iter().map(|i| i as usize).collect();
            out.extend(ix.as_chunks::<3>().0.iter().map(|k| k.map(at)));
        }
        None => out.extend((0..p.len() / 3).map(|k| [at(k * 3), at(k * 3 + 1), at(k * 3 + 2)])),
    }
}

/// Собрать карту проходов. Считается в своём потоке, игра не ждёт.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    world: Res<WorldReady>,
    walk: Option<Res<Walk>>,
    drawing: Option<Res<Drawing>>,
    ways: Option<Res<Ways>>,
    meshes: Res<Assets<Mesh>>,
    chunks: Query<&Children, With<Chunk>>,
    land: Query<(&Name, &Mesh3d), Without<Piece>>,
    pieces: Query<(&Piece, &Mesh3d, &Transform, Option<&bevy::camera::visibility::VisibilityRange>)>,
    fires: Query<(&Name, &GlobalTransform), Without<Piece>>,
) {
    if ways.is_some() {
        return;
    }
    if let Some(d) = drawing {
        if let Ok(g) = d.0.lock().unwrap().try_recv() {
            commands.insert_resource(Ways(Arc::new(g)));
            commands.remove_resource::<Drawing>();
        }
        return;
    }
    let (true, Some(walk)) = (world.0, walk) else { return };
    let w = &walk.0;
    let mut s = Survey { water: w.water, ..default() };
    for e in chunks.iter().flat_map(|c| c.iter()) {
        if let Ok((name, mesh)) = land.get(e) {
            let Some(mesh) = meshes.get(mesh) else { continue };
            match name.as_str() {
                "ground" => triangles(mesh, &Transform::IDENTITY, &mut s.ground),
                "road" | "plaza" => triangles(mesh, &Transform::IDENTITY, &mut s.road),
                "meadow" => triangles(mesh, &Transform::IDENTITY, &mut s.mixed),
                _ => {}
            }
        } else if let Ok((piece, mesh, t, range)) = pieces.get(e) {
            // из ступеней подробности берём ближнюю
            if range.is_some_and(|r| r.start_margin.start > 0.0) {
                continue;
            }
            match piece.0.as_str() {
                "fir" => s.posts.push((t.translation, 0.07 * t.scale.x)),
                "oak" | "aut" | "pink" => s.posts.push((t.translation, 0.05 * t.scale.x)),
                "bush" => s.posts.push((t.translation, 0.35 * t.scale.x)),
                "bird" | "traveller" | "mill_blades" => {}
                n if n.starts_with("tuft") => {}
                _ => {
                    if let Some(m) = meshes.get(mesh) {
                        triangles(m, t, &mut s.solid);
                    }
                }
            }
        }
    }
    for (n, t) in &fires {
        if n.as_str() == "пламя" {
            s.posts.push((t.translation(), 0.85 * t.scale().x));
        }
    }
    for line in &w.edges {
        s.walls.extend(line.windows(2).map(|p| (p[0], p[1])));
    }
    let (x0, x1, z0, z1) = w.limits;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let g = Grid::build(Vec2::new(x0, z0), Vec2::new(x1, z1), &s);
        // посмотреть глазами, где проход: COMPANION_MAP=карта.pgm
        if let Ok(file) = std::env::var("COMPANION_MAP") {
            let mut out = format!("P5 {} {} 255\n", g.w, g.h).into_bytes();
            out.extend(g.cost.iter().map(|c| match c {
                0 => 0u8,
                c if *c <= 10 => 255,
                _ => 150,
            }));
            let _ = std::fs::write(file, out);
        }
        let _ = tx.send(g);
    });
    commands.insert_resource(Drawing(Mutex::new(rx)));
}

/// Всё, что может сдвинуться и сейчас стоит на карте.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Obstacles<'w, 's> {
    boxes: Query<'w, 's, (&'static Collider, &'static GlobalTransform, &'static CollisionLayers), Without<Walker>>,
    roster: Res<'w, crate::words::Roster>,
}

/// Половины сторон коробки вокруг формы.
fn half(c: &Collider) -> Vec3 {
    let s = c.shape_scaled();
    if let Some(b) = s.as_cuboid() {
        return Vec3::new(b.half_extents.x, b.half_extents.y, b.half_extents.z);
    }
    let b = s.compute_local_aabb().half_extents();
    Vec3::new(b.x, b.y, b.z)
}

impl Obstacles<'_, '_> {
    /// Коробки в мире; `me` и `goal` сами себе не мешают.
    pub fn list(&self, me: Entity, goal: Option<Entity>) -> Vec<Block> {
        let solid = LayerMask::from([Layer::House, Layer::Door, Layer::Loose]);
        let mut out: Vec<Block> = self
            .boxes
            .iter()
            .filter(|(_, _, l)| (l.memberships & solid) != LayerMask::NONE)
            .map(|(c, t, _)| Block::new(t.translation(), t.rotation(), half(c)))
            .collect();
        out.extend(
            self.roster
                .0
                .iter()
                .filter(|p| p.entity != me && Some(p.entity) != goal && p.seat.is_none())
                .map(|p| Block::new(p.at, Quat::IDENTITY, Vec3::new(0.2, 0.8, 0.2))),
        );
        out
    }
}

/// Дом изнутри: где пол, где вход и что стоит. Координаты — самого дома,
/// поэтому на ходу ничего не меняется.
pub struct Inside {
    pub grid: Grid,
    pub blocks: Vec<Block>,
    pub floor: f32,
    /// Перед дверью снаружи и сразу за ней внутри.
    pub outer: Vec3,
    pub inner: Vec3,
}

/// Насколько близко к мебели проходит середина капсулы.
pub const TIGHT: f32 = 0.27;

impl Inside {
    pub fn new(home: &Home, at: &GlobalTransform, blocks: &[Block]) -> Option<Self> {
        let d = home.0.doors.first()?;
        let v = home_walk::home::v;
        let floor = d.hinge.1;
        let c = v(d.hinge) + v(d.leaf);
        let side = c.z.signum();
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for (c, s) in &home.0.colliders {
            // стены: выше пола по пояс
            if c.1 + s.1 / 2.0 > floor + 0.9 {
                lo = lo.min(v(*c) - v(*s) / 2.0);
                hi = hi.max(v(*c) + v(*s) / 2.0);
            }
        }
        let mut grid = Grid::empty(Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z), 0.08);
        grid.height.fill(floor);
        grid.cost.fill(10);
        // коробки мира — в координаты дома
        let to = at.affine();
        let near = blocks.iter().map(|b| Block { half: b.half, inv: b.inv * to }).filter(|b| b.center().length() < 8.0).collect();
        Some(Self { grid, blocks: near, floor, outer: Vec3::new(c.x, 0.0, c.z + side * 1.0), inner: Vec3::new(c.x, floor, c.z - side * 0.85) })
    }
}
