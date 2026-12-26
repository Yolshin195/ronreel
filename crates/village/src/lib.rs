//! Дальняя деревня. Что где стоит — `assets/worlds/dusk/dusk.village.ron`
//! (пишет `tools/world/build.py`), модели — `assets/homes/village/village.glb`
//! (пишет `tools/village/build.py`): один рисованный лист на всё, у каждой
//! модели есть вид издали (`имя_lo`).
//!
//! Таверна и домик под соломой — обычные дома [`home_walk`], в них можно
//! зайти. Паровая повозка — машина со стоянки ([`camp_lot::vehicle`]), только
//! стоит здесь. Землю, лес, воду и костры рисует сама карта.
//!
//! Всё грузится вместе с картой, до первого кадра: по дороге к деревне
//! ничего не подгружается и кадр не замирает.

use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh};
use bevy::prelude::*;
use camp_lot::paint::PaintPlugin;
use camp_lot::vehicle::{self, RangePlugin, ShowRange, VehicleDef, VehiclePlugin};
use home_walk::data::*;
use home_walk::home::{v, Home, HomeCorePlugin, Loading, RonText, Shell, Spawner, Spot};
use home_walk::physics::{ground, Door};
use serde::Deserialize;
use std::collections::HashMap;

/// Имя корня деревни в мире.
pub const ROOT: &str = "village";
/// Ближе этого видна подробная модель дома, куда можно зайти.
const NEAR: f32 = 55.0;
const DIR: &str = "homes";

#[derive(Deserialize, Debug, Clone)]
#[serde(rename = "Village")]
pub struct VillageDef {
    pub model: String,
    pub kinds: HashMap<String, Kind>,
    /// Модель, где, поворот (градусы), размер.
    pub place: Vec<(String, V3, f32, f32)>,
    pub homes: Vec<HomeAt>,
    pub items: Vec<ItemAt>,
    pub seats: Vec<SeatDef>,
    pub lights: Vec<LightDef>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Kind {
    /// Дальше этого — вид издали, метры.
    pub near: f32,
    /// Коробки столкновений: середина, полный размер, поворот (градусы).
    pub boxes: Vec<(V3, V3, f32)>,
}

pub struct VillagePlugin {
    /// Файл расстановки внутри assets.
    pub file: String,
}

#[derive(Resource)]
struct Source {
    file: Handle<RonText>,
    items: Handle<RonText>,
    model: Handle<Gltf>,
    homes: Vec<(Handle<RonText>, Option<Handle<RonText>>)>,
}

/// Деревня уже в мире (модели домов ещё могут догружаться).
#[derive(Resource)]
pub struct VillageSpawned;

/// Дом деревни: дверь у него открыта с самого начала.
#[derive(Component)]
struct Welcome;

/// Крутится вокруг своей оси X: колесо мельницы.
#[derive(Component)]
struct Turning(f32);

impl Plugin for VillagePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HomeCorePlugin>() {
            app.add_plugins(HomeCorePlugin);
        }
        if !app.is_plugin_added::<VehiclePlugin>() {
            app.add_plugins((VehiclePlugin, RangePlugin, PaintPlugin));
        }
        // пока деревни нет, мир считается незагруженным
        app.world_mut().resource_mut::<Loading>().total += 1;
        let file = self.file.clone();
        app.add_systems(Startup, move |mut commands: Commands, s: Res<AssetServer>| {
            commands.insert_resource(Source {
                file: s.load(file.clone()),
                items: s.load(format!("{DIR}/items.ron")),
                model: default(),
                homes: vec![],
            });
        })
        .add_systems(
            Update,
            (
                spawn.run_if(resource_exists::<Source>.and_then(not(resource_exists::<VillageSpawned>))),
                shells_far,
                turn,
                open_doors.run_if(|l: Res<Loading>| l.done()),
            ),
        );
    }
}

fn read<T: serde::de::DeserializeOwned>(what: &str, text: &str) -> T {
    parse(what, text).unwrap_or_else(|e| panic!("{e}"))
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    mut commands: Commands,
    server: Res<AssetServer>,
    texts: Res<Assets<RonText>>,
    (gltfs, meshes): (Res<Assets<Gltf>>, Res<Assets<GltfMesh>>),
    mut src: ResMut<Source>,
    mut loading: ResMut<Loading>,
) {
    let (Some(file), Some(items)) = (texts.get(&src.file), texts.get(&src.items)) else { return };
    let def: VillageDef = read("village", &file.0);
    if src.homes.is_empty() {
        src.model = server.load(def.model.clone());
        src.homes = def
            .homes
            .iter()
            .map(|h| {
                let car = h.home == "steam";
                (server.load(format!("{DIR}/{}.ron", h.home)), car.then(|| server.load(format!("{DIR}/vehicles/{}.ron", h.home))))
            })
            .collect();
        return;
    }
    // модели нужны целиком: по дороге ничего не должно догружаться
    if !server.is_loaded_with_dependencies(&src.model) {
        return;
    }
    let Some(model) = gltfs.get(&src.model) else { return };
    let mut homes = vec![];
    for ((h, car), at) in src.homes.iter().zip(&def.homes) {
        let Some(h) = texts.get(h) else { return };
        let car = match car {
            Some(c) => match texts.get(c) {
                Some(t) => Some(read::<VehicleDef>(&at.home, &t.0)),
                None => return,
            },
            None => None,
        };
        homes.push((read::<HomeDef>(&at.home, &h.0), car));
    }

    // дома, костровые места, лампы
    let camp = CampDef {
        ground: String::new(),
        terrain: String::new(),
        homes: def.homes.clone(),
        items: def.items.clone(),
        colliders: vec![],
        lights: def.lights.clone(),
        seats: def.seats.clone(),
        spawn: (0.0, 0.0, 0.0),
        spawn_yaw: 0.0,
    };
    let lib: ItemLib = read("items.ron", &items.0);
    let mut s = Spawner { server: &server, dir: DIR, lib: &lib, count: 0 };
    let (defs, cars): (Vec<_>, Vec<_>) = homes.into_iter().unzip();
    let (root, bodies) = s.place(&mut commands, ROOT, &camp, defs, Transform::default());
    for ((body, car), at) in bodies.into_iter().zip(cars).zip(&def.homes) {
        commands.entity(body).insert(Welcome);
        let lod = match &car {
            Some(c) => format!("shells/{}", c.lod),
            None => format!("shells/{}_far", at.home),
        };
        let far = s.model(&mut commands, body, &lod, Transform::default());
        commands.entity(far).insert(ShowRange(if car.is_some() { vehicle::FAR } else { NEAR }, f32::MAX));
        if let Some(c) = car {
            let tf = Transform::from_translation(v(at.at)).with_rotation(Quat::from_rotation_y(at.yaw.to_radians()));
            vehicle::equip(&mut commands, &mut s, body, tf, c);
        }
    }

    // всё остальное: одна сетка на модель, сколько бы раз она ни стояла
    let mat_name: HashMap<_, _> = model.named_materials.iter().map(|(n, h)| (h.id().untyped(), n.to_string())).collect();
    let parts = |name: &str| -> Vec<(Handle<Mesh>, Option<Handle<StandardMaterial>>, String)> {
        let Some(m) = model.named_meshes.get(name).and_then(|h| meshes.get(h)) else { return vec![] };
        m.primitives
            .iter()
            .map(|p| {
                let name = p.material.as_ref().and_then(|h| mat_name.get(&h.id().untyped())).cloned().unwrap_or_default();
                // обычный материал лежит рядом с описанием из glTF, под именем «…/std»
                let std = p.material.as_ref().and_then(|h| h.path()).and_then(|a| Some(server.load(a.clone().with_label(format!("{}/std", a.label()?)))));
                (p.mesh.clone(), std, name)
            })
            .collect()
    };
    let mut cache: HashMap<&str, [Vec<_>; 2]> = HashMap::new();
    for (name, at, yaw, size) in &def.place {
        let Some(kind) = def.kinds.get(name) else {
            warn!("деревня: нет описания «{name}»");
            continue;
        };
        let views = cache.entry(name).or_insert_with(|| [parts(name), parts(&format!("{name}_lo"))]);
        if views[0].is_empty() {
            warn!("деревня: нет модели «{name}»");
        }
        let tf = Transform::from_translation(v(*at)).with_rotation(Quat::from_rotation_y(yaw.to_radians())).with_scale(Vec3::splat(*size));
        let e = commands.spawn((Name::new(name.clone()), tf, Visibility::default(), ChildOf(root))).id();
        if name == "mill_wheel" {
            commands.entity(e).insert(Turning(0.35));
        }
        for (view, (from, to)) in views.iter().zip([(0.0, kind.near), (kind.near, f32::MAX)]) {
            let range = VisibilityRange {
                start_margin: if from > 0.0 { from..from + 1.0 } else { 0.0..0.0 },
                end_margin: if to < f32::MAX { to..to + 1.0 } else { 1e6..1e6 },
                use_aabb: false,
            };
            for (mesh, mat, mat_name) in view {
                let mut p = commands.spawn((GltfMaterialName(mat_name.clone()), Mesh3d(mesh.clone()), range.clone(), ChildOf(e)));
                if let Some(m) = mat {
                    p.insert(MeshMaterial3d(m.clone()));
                }
            }
        }
        if !kind.boxes.is_empty() {
            let shape = Collider::compound(
                kind.boxes.iter().map(|(c, s, a)| (v(*c) * *size, Quat::from_rotation_y(a.to_radians()), Collider::cuboid(s.0 * size, s.1 * size, s.2 * size))).collect(),
            );
            commands.spawn((Name::new(name.clone()), ground(shape), tf.with_scale(Vec3::ONE)));
        }
    }
    loading.total += s.count;
    loading.total -= 1;
    commands.remove_resource::<Source>();
    commands.insert_resource(VillageSpawned);
}

/// Подробный дом виден только вблизи; у повозки это делает сам `camp_lot`.
fn shells_far(mut commands: Commands, new: Query<(Entity, &Shell), Added<Shell>>, ours: Query<(), (With<Welcome>, Without<vehicle::Vehicle>)>) {
    for (e, s) in &new {
        if ours.contains(s.0) {
            commands.entity(e).insert(ShowRange(0.0, NEAR));
        }
    }
}

fn turn(time: Res<Time>, mut q: Query<(&Turning, &mut Transform)>) {
    for (t, mut tf) in &mut q {
        tf.rotate_local_x(t.0 * time.delta_secs());
    }
}

/// Двери открыты: заходи.
fn open_doors(mut doors: Query<&mut Door>, homes: Query<(), (With<Welcome>, With<Home>)>, spots: Query<(&Spot, &ChildOf)>, mut done: Local<bool>) {
    if *done {
        return;
    }
    *done = true;
    for (s, parent) in &spots {
        if let Spot::Door(d) = s
            && homes.contains(parent.parent())
            && let Ok(mut door) = doors.get_mut(*d)
        {
            door.open = true;
        }
    }
}
