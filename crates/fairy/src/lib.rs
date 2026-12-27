//! Сказочный лес с улочкой: уголок в стороне от кольцевой дороги долины.
//!
//! Готовых моделей и картинок здесь нет. Земля, деревья, хижины и два паровых
//! дома на колёсах лепятся при запуске из семечка ([`noise::SEED`]), рисунок
//! коры, соломы и камня считает шейдер. Свет у места свой ([`mood`]): подходишь —
//! закат долины сменяется утром под кронами, уходишь — всё как было.
//!
//! Долина не меняется: на диске ни один её файл не тронут, в памяти под лесом
//! опускается её луг и убираются деревья, которые стояли на этом месте.

pub mod couple;
pub mod house;
pub mod land;
pub mod material;
pub mod mesh;
pub mod mood;
pub mod noise;
pub mod plan;
pub mod props;
pub mod trees;
pub mod wagon;

use avian3d::prelude::*;
use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::camera::visibility::{NoFrustumCulling, VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::mesh::{MeshTag, VertexAttributeValues};
use bevy::prelude::*;
use bevy::tasks::ComputeTaskPool;
use dusk_world::material::DuskMaterial;
use dusk_world::{Chunk, Piece, WorldReady, BLENDER_TO_BEVY};
use home_walk::data::{HomeDef, ToggleDef};
use home_walk::home::{Home, Loading, Reach, Spot, Toggle};
use home_walk::physics::{ground, house_body, house_part, spawn_door};
use std::f32::consts::TAU;

use couple::{Part, Wall};
use land::{edge, Land, CENTER};
use material::{fairy_material, AirMaterial, FairyMaterial};
use mesh::Sculpt;
use mood::{air, FairyAssets, Mood};
use noise::{noise as wild, Rng};
use plan::House;

/// Имя корня места в мире.
pub const ROOT: &str = "fairy";

pub struct FairyPlugin;

/// Место построено.
#[derive(Resource)]
pub struct FairyReady;

impl Plugin for FairyPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "common.wesl");
        embedded_asset!(app, "fairy.wesl");
        embedded_asset!(app, "prepass.wesl");
        embedded_asset!(app, "air.wesl");
        let common: Handle<Shader> = load_embedded_asset!(app, "common.wesl");
        std::mem::forget(common);
        app.add_plugins((MaterialPlugin::<FairyMaterial>::default(), MaterialPlugin::<AirMaterial>::default()))
            .init_resource::<Mood>()
            .init_resource::<couple::Coupling>()
            .init_resource::<couple::Ajar>();
        // пока леса нет, мир считается незагруженным: герой ждёт
        app.world_mut().get_resource_or_init::<Loading>().total += 1;
        app.add_systems(Update, build.run_if(|w: Res<WorldReady>| w.0).run_if(not(resource_exists::<FairyReady>)))
            .add_systems(FixedUpdate, couple::roll.run_if(resource_exists::<FairyReady>))
            .add_systems(Update, (couple::pose, swap).run_if(resource_exists::<FairyReady>))
            .add_systems(PostUpdate, mood::blend.after(TransformSystems::Propagate));
    }
}

/// Чьё это место, когда смотришь издалека: лес виден только с подхода, а с
/// поляны и с заставки долина остаётся точно такой, какой была.
#[derive(Component, Clone, Copy, PartialEq)]
enum Side {
    Forest,
    Valley,
}

/// Съезд с дороги: автобусу нужно место на поворот.
const MOUTH: Vec2 = Vec2::new(-90.0, 32.0);

/// Ближе к лесу, чем столько метров, на месте луга встаёт лес.
const NEAR: f32 = 100.0;

/// Расстояние от точки до края леса.
fn away(p: Vec3, base: f32) -> f32 {
    let q = Vec2::new(p.x, p.z) - CENTER;
    let flat = (q.length() * (1.0 - 1.0 / edge(q).max(1.0))).max(0.0);
    flat.hypot((p.y - base - 25.0).max(0.0))
}

fn swap(ours: Res<FairyAssets>, eye: Query<&GlobalTransform, With<dusk_walk::view::WalkCamera>>, mut things: Query<(&Side, &mut Visibility)>, mut near: Local<Option<bool>>) {
    let Ok(eye) = eye.single() else { return };
    let limit = if *near == Some(true) { NEAR + 10.0 } else { NEAR };
    let now = away(eye.translation(), ours.base) < limit;
    if *near == Some(now) {
        return;
    }
    *near = Some(now);
    for (s, mut v) in &mut things {
        *v = if (*s == Side::Forest) == now { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Все сетки места. Лепятся разом на всех ядрах.
#[derive(Default)]
struct Stock {
    trees: Vec<Vec<Vec<Mesh>>>,
    bushes: Vec<[Mesh; 2]>,
    ferns: Vec<Mesh>,
    rocks: Vec<Mesh>,
    mushrooms: Vec<Mesh>,
    houses: Vec<house::Built>,
    posts: Vec<Mesh>,
    ground: Vec<Mesh>,
    grass: Vec<(Vec3, Mesh)>,
    misc: Vec<Mesh>,
    wagons: Vec<wagon::Built>,
}

const BUSHES: usize = 5;

fn stock(land: &Land, trees: &[plan::Tree]) -> Stock {
    let room = plan::room(trees);
    let dark = plan::dark(trees);
    let (room, dark) = (&room, &dark);
    enum Out {
        Tree(usize, usize, usize, Mesh),
        Bush(usize, [Mesh; 2]),
        Small(Vec<Mesh>, Vec<Mesh>, Vec<Mesh>),
        House(usize, house::Built),
        Ground(Vec<Mesh>),
        Grass(Vec<(Vec3, Mesh)>),
        Misc(Vec<Mesh>),
        Wagon(usize, wagon::Built),
    }
    let all = ComputeTaskPool::get_or_init(Default::default).scope(|s| {
        for (i, k) in trees::SORTS.iter().enumerate() {
            for seed in 0..2 {
                for lod in 0..3 {
                    s.spawn(async move { Out::Tree(i, seed, lod, trees::tree(k, (i * 2 + seed + 1) as u64, lod)) });
                }
            }
        }
        for i in 0..BUSHES {
            s.spawn(async move {
                let bloom = [None, Some(0xe8a0b8), None, Some(0xf0e6d0), Some(0xb08ae0)][i];
                Out::Bush(i, [0, 1].map(|l| trees::bush(i as u64 + 1, l, bloom)))
            });
        }
        s.spawn(async { Out::Small((1..4).map(trees::fern).collect(), (1..5).map(trees::rock).collect(), (1..4).map(trees::mushrooms).collect()) });
        for (i, h) in plan::HOUSES.iter().enumerate() {
            s.spawn(async move { Out::House(i, match h.0 { House::Thatched => house::thatched(h.3), House::Timbered => house::timbered(h.3) }) });
        }
        s.spawn(async move { Out::Ground(land::ground(land, dark)) });
        s.spawn(async move { Out::Grass(land::grass(land, room, dark)) });
        s.spawn(async move { Out::Misc(misc(land)) });
        s.spawn(async { Out::Wagon(0, wagon::first()) });
        s.spawn(async { Out::Wagon(1, wagon::second()) });
    });
    let mut o = Stock::default();
    let mut t: Vec<_> = vec![];
    let (mut b, mut h, mut w) = (vec![], vec![], vec![]);
    for x in all {
        match x {
            Out::Tree(i, s, l, m) => t.push(((i, s, l), m)),
            Out::Bush(i, m) => b.push((i, m)),
            Out::Small(f, r, m) => (o.ferns, o.rocks, o.mushrooms) = (f, r, m),
            Out::House(i, m) => h.push((i, m)),
            Out::Ground(m) => o.ground = m,
            Out::Grass(m) => o.grass = m,
            Out::Misc(m) => o.misc = m,
            Out::Wagon(i, m) => w.push((i, m)),
        }
    }
    t.sort_by_key(|x| x.0);
    let mut it = t.into_iter().map(|x| x.1);
    o.trees = (0..trees::SORTS.len()).map(|_| (0..2).map(|_| it.by_ref().take(3).collect()).collect()).collect();
    b.sort_by_key(|x| x.0);
    h.sort_by_key(|x| x.0);
    w.sort_by_key(|x| x.0);
    o.bushes = b.into_iter().map(|x| x.1).collect();
    o.houses = h.into_iter().map(|x| x.1).collect();
    o.wagons = w.into_iter().map(|x| x.1).collect();
    o.posts = (1..4).map(props::lamp_post).collect();
    o
}

/// Огонь лагеря (координаты места).
fn fire(land: &Land) -> Vec3 {
    land.at(land::CAMP.x, land::CAMP.y)
}

/// Заборы: ломаные на земле.
fn fences(land: &Land) -> Vec<Vec<Vec3>> {
    [
        vec![(24.6, -5.6), (27.4, -4.4), (31.5, -4.0), (35.6, -5.2)],
        vec![(23.9, -9.8), (24.6, -5.6)],
        vec![(-44.0, 9.6), (-40.0, 8.9), (-38.6, 8.7)],
        vec![(-34.4, 7.8), (-31.0, 7.2), (-30.0, 3.4)],
        vec![(-8.5, 12.6), (-5.5, 12.4), (-2.5, 12.6)],
        vec![(17.2, -26.2), (19.8, -27.6), (20.6, -29.4)],
    ]
    .iter()
    .map(|l| l.iter().map(|&(x, z)| land.at(x, z)).collect())
    .collect()
}

/// Штучные вещи одной сеткой каждая.
fn misc(land: &Land) -> Vec<Mesh> {
    let mut s = Sculpt::new(500);
    for l in fences(land) {
        props::fence(&mut s, &l, 0.95);
    }
    // плиты к дверям и у домов на колёсах
    let p = |x: f32, z: f32| land.at(x, z);
    props::slabs(&mut s, &[p(-2.9, 4.1), p(-2.6, 6.0), p(-1.6, 7.6)], 0.22);
    props::slabs(&mut s, &[p(22.6, -13.8), p(25.0, -13.8), p(26.9, -14.2)], 0.25);
    props::slabs(&mut s, &[p(21.0, -18.0), p(17.6, -19.0), p(15.0, -19.3)], 0.2);
    props::slabs(&mut s, &[p(25.0, -27.0), p(28.2, -27.2), p(30.0, -27.0)], 0.2);
    // лагерь: брёвна, вещи
    let c = land::CAMP;
    for (a, r) in [(0.6f32, 2.5f32), (2.2, 2.6), (4.0, 2.5)] {
        props::log_seat(&mut s, land.at(c.x + a.cos() * r, c.y + a.sin() * r), -a + 1.57);
    }
    for (x, z, k, y) in [(-19.4, -21.0, 0.55, 0.3), (-19.9, -21.8, 0.48, 0.9), (-19.5, -21.2, 0.0, 0.0), (15.6, 9.2, 0.6, 0.2), (16.4, 9.9, 0.5, 1.1), (-41.2, 6.0, 0.55, 0.5)] {
        if k > 0.0 {
            props::crate_box(&mut s, land.at(x, z), k, y);
        }
    }
    for (x, z) in [(14.9, 10.2), (-40.4, 6.9), (15.0, -14.4), (31.0, -21.8), (-11.0, -28.0)] {
        props::barrel(&mut s, land.at(x, z), 0.30, 0.82);
    }
    let mut out = vec![s.build(), props::well(), props::tent(), props::wain(81), props::wain(82), props::campfire(), props::ring(), props::hay_cart()];
    // гирлянды над улочкой и лагерем
    let mut s = Sculpt::new(501);
    let up = |x: f32, z: f32, y: f32| land.at(x, z) + Vec3::Y * y;
    props::bunting(&mut s, up(-17.2, -4.6, 6.0), up(-23.4, -28.8, 5.2), 0.9);
    props::bunting(&mut s, up(-23.4, -28.8, 5.6), up(-4.8, -28.0, 5.4), 0.9);
    props::bunting(&mut s, up(14.2, -21.6, 5.0), up(30.6, -25.0, 5.0), 0.6);
    props::fairy_lights(&mut s, up(16.8, -31.4, 4.6), up(31.2, -29.2, 4.9), 0.6, 0.55);
    props::fairy_lights(&mut s, up(14.6, -17.8, 4.6), up(27.6, -13.0, 4.0), 0.6, 0.55);
    out.push(s.build());
    out.push(props::old_wheel(plan::WHEEL_R));
    out.push(land::driveway(land));
    out
}

fn tag(r: f32, g: f32, b: f32) -> MeshTag {
    let q = |v: f32| (v * 128.0).round().clamp(1.0, 255.0) as u32;
    MeshTag::new(q(r) | q(g) << 8 | q(b) << 16)
}

/// Дальше деревья тают в дымке.
const FADE: f32 = 128.0;

fn range(from: f32, to: f32) -> VisibilityRange {
    let m = |d: f32| if d == 0.0 || d == f32::MAX { d.min(1e6)..d.min(1e6) } else if d == FADE { NEAR..d } else { d * 0.92..d };
    VisibilityRange { start_margin: m(from), end_margin: m(to), use_aabb: false }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn build(
    mut commands: Commands,
    mut loading: ResMut<Loading>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut paints, mut airs): (ResMut<Assets<FairyMaterial>>, ResMut<Assets<AirMaterial>>),
    chunks: Query<(&Chunk, &Children)>,
    parts: Query<(&Name, &Mesh3d, &MeshMaterial3d<DuskMaterial>), Without<Piece>>,
    pieces: Query<(Entity, &Piece, &Transform)>,
) {
    let start = std::time::Instant::now();
    // 1. земля долины: читаем высоты и опускаем луг под лесом
    let mut tris = vec![];
    let mut under = vec![];
    let mut look = vec![];
    for (c, children) in &chunks {
        let mid = (Vec2::new(c.0 as f32 + 0.5, -(c.1 as f32 + 0.5)) * 64.0 - CENTER).abs();
        if mid.x > 145.0 || mid.y > 140.0 {
            continue;
        }
        for e in children.iter() {
            if let Ok((name, mesh, paint)) = parts.get(e)
                && name.as_str() == "ground"
                && let Some(m) = meshes.get(mesh)
            {
                tris.extend(land::triangles(m));
                under.push((e, mesh.0.clone(), paint.clone()));
            }
        }
    }
    let land = Land::new(&tris);
    let at = |x: f32, z: f32| Vec2::new(x, z) - CENTER;
    for (e, h, paint) in under {
        let inside = |p: &[f32; 3]| edge(at(p[0], p[2])) < 0.86;
        let touch = meshes.get(&h).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)).is_some_and(|a| matches!(a, VertexAttributeValues::Float32x3(p) if p.iter().any(inside)));
        if !touch {
            continue;
        }
        // издалека луг прежний
        if let Some(m) = meshes.get(&h).cloned() {
            look.push((m, paint));
            commands.entity(e).insert((Side::Forest, Visibility::default()));
        }
        if let Some(mut m) = meshes.get_mut(&h)
            && let Some(VertexAttributeValues::Float32x3(p)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for v in p.iter_mut().filter(|v| inside(v)) {
                v[1] -= 1.6;
            }
        }
    }
    for (e, p, t) in &pieces {
        let q = at(t.translation.x, t.translation.z);
        let tuft = p.0.starts_with("tuft");
        // у конца улочки дальше: там просвет к старому колесу
        let gap = land::to_line(&[Vec2::new(24.0, -30.0), Vec2::new(41.0, -84.0)], q).0 < 9.5;
        if edge(q) < 1.0 || gap || land::to_line(&land.drive, q).0 < if tuft { 3.0 } else { 5.5 } || q.distance(MOUTH) < 8.0 {
            commands.entity(e).remove::<Piece>().insert((Side::Valley, Visibility::Hidden));
        }
    }

    for (m, paint) in look {
        commands.spawn((Name::new("луг издалека"), Mesh3d(meshes.add(m)), paint, Side::Valley, Visibility::Hidden));
    }

    // 2. лепим всё
    let trees = plan::trees(&land);
    let made = stock(&land, &trees);
    let total = |m: &Mesh| m.indices().map_or(0, |i| i.len() / 3);
    let own = made.ground.iter().chain(made.grass.iter().map(|g| &g.1)).chain(&made.misc).chain(made.houses.iter().map(|h| &h.mesh)).chain(made.wagons.iter().map(|h| &h.mesh)).map(total).sum::<usize>();

    let assets = FairyAssets {
        paint: paints.add(fairy_material(air(0.0, land.base))),
        air: [0.0, 1.0, 2.0, 3.0].map(|k| airs.add(AirMaterial { air: air(0.0, land.base), what: Vec4::new(k, if k == 0.0 { 0.15 } else { 0.42 }, 0.0, 0.0) })),
        base: land.base,
    };
    let mat = MeshMaterial3d(assets.paint.clone());
    let origin = Vec3::new(CENTER.x, land.base, CENTER.y);
    let root = commands.spawn((Name::new(ROOT), Transform::from_translation(origin), Visibility::default(), Side::Forest)).id();
    let here = |x: f32, z: f32| land.at(x, z);

    for m in made.ground {
        commands.spawn((Name::new("земля леса"), Mesh3d(meshes.add(m)), mat.clone(), NotShadowCaster, ChildOf(root)));
    }
    for (p, m) in made.grass {
        let v = VisibilityRange { start_margin: 0.0..0.0, end_margin: 44.0..54.0, use_aabb: false };
        commands.spawn((Name::new("трава леса"), Mesh3d(meshes.add(m)), mat.clone(), Transform::from_translation(p), v, NotShadowCaster, ChildOf(root)));
    }

    // деревья
    let sorts: Vec<Vec<Vec<Handle<Mesh>>>> = made.trees.into_iter().map(|a| a.into_iter().map(|b| b.into_iter().map(|m| meshes.add(m)).collect()).collect()).collect();
    let mut g = Rng::new(31);
    for t in &trees {
        let e = edge(t.at);
        let y = if e > 0.93 { land.valley(t.at) } else { land.h(t.at) };
        let tf = Transform::from_xyz(t.at.x, y - 0.12, t.at.y).with_rotation(Quat::from_rotation_y(t.yaw)).with_scale(Vec3::splat(t.size));
        let k = g.r(0.86, 1.14);
        let tint = tag(k * g.r(0.94, 1.12), k, k * g.r(0.88, 1.06));
        for (l, (a, b)) in [(0.0, 26.0), (26.0, 62.0), (62.0, FADE)].into_iter().enumerate() {
            let m = &sorts[t.sort][(t.seed as usize - 1) % 2][l];
            let mut c = commands.spawn((Name::new("дерево"), Mesh3d(m.clone()), mat.clone(), tf, tint.clone(), range(a, b), ChildOf(root)));
            if e > 0.78 {
                c.insert(NotShadowCaster);
            }
        }
        let r = trees::SORTS[t.sort].girth * t.size;
        commands.spawn((Name::new("ствол"), ground(Collider::cylinder(r * 1.08, 7.0)), Transform::from_translation(origin + Vec3::new(t.at.x, y + 3.2, t.at.y))));
    }

    // кусты, папоротники, камни, грибы
    let small = |v: Vec<Mesh>, meshes: &mut Assets<Mesh>| -> Vec<Handle<Mesh>> { v.into_iter().map(|m| meshes.add(m)).collect() };
    let bushes: Vec<[Handle<Mesh>; 2]> = made.bushes.into_iter().map(|b| b.map(|m| meshes.add(m))).collect();
    let (ferns, rocks, mush) = (small(made.ferns, &mut meshes), small(made.rocks, &mut meshes), small(made.mushrooms, &mut meshes));
    let room = plan::room(&trees);
    let mut taken: Vec<(Vec2, f32)> = vec![];
    let fire_at = fire(&land);
    let mut put = |commands: &mut Commands, g: &mut Rng, n: usize, gap: f32, off: f32, spread: Vec2, f: &mut dyn FnMut(&mut Commands, &mut Rng, Vec2)| {
        let mut left = n;
        for _ in 0..n * 60 {
            if left == 0 {
                break;
            }
            let p = Vec2::new(g.s(spread.x), g.s(spread.y));
            let wagons = ((p - Vec2::new(1.5, 2.0)) / Vec2::new(12.5, 5.0)).length();
            if edge(p) > 0.99 || land.off_path(p) < off || room(p) < gap * 0.6 || wagons < 1.0 || taken.iter().any(|t| t.0.distance(p) < t.1 + gap) || wild(Vec3::new(p.x * 0.12, 5.0, p.y * 0.12)) < 0.36 {
                continue;
            }
            taken.push((p, gap));
            f(commands, g, p);
            left -= 1;
        }
    };
    put(&mut commands, &mut g, 190, 1.0, 1.3, Vec2::new(62.0, 45.0), &mut |commands, g, p| {
        let k = g.n(BUSHES);
        let s = g.r(0.7, 1.55);
        let tf = Transform::from_translation(here(p.x, p.y) - Vec3::Y * 0.08).with_rotation(Quat::from_rotation_y(g.r(0.0, TAU))).with_scale(Vec3::splat(s));
        let q = g.r(0.82, 1.15);
        for (l, r) in [range(0.0, 24.0), range(24.0, f32::MAX)].into_iter().enumerate() {
            commands.spawn((Name::new("куст"), Mesh3d(bushes[k][l].clone()), mat.clone(), tf, tag(q, q, q * 0.95), r, ChildOf(root)));
        }
    });
    // живая изгородь по краю: за ней уже луга долины
    for i in 0..150 {
        let a = i as f32 / 150.0 * TAU;
        let p = Vec2::new(a.cos(), a.sin()) * land::HALF * g.r(0.97, 1.07);
        if land::to_line(&land.drive, p).0 < 4.5 {
            continue;
        }
        let k = g.n(BUSHES);
        let y = land.valley(p) - 0.2;
        let tf = Transform::from_xyz(p.x, y, p.y).with_rotation(Quat::from_rotation_y(g.r(0.0, TAU))).with_scale(Vec3::splat(g.r(1.7, 2.9)));
        let q = g.r(0.78, 1.05);
        for (l, r) in [range(0.0, 24.0), range(24.0, f32::MAX)].into_iter().enumerate() {
            commands.spawn((Name::new("куст"), Mesh3d(bushes[k][l].clone()), mat.clone(), tf, tag(q, q, q * 0.95), r, NotShadowCaster, ChildOf(root)));
        }
    }
    put(&mut commands, &mut g, 60, 0.9, 0.6, Vec2::new(55.0, 40.0), &mut |commands, g, p| {
        let r = g.r(0.22, 0.75);
        let q = here(p.x, p.y);
        let tf = Transform::from_translation(q - Vec3::Y * r * 0.12).with_rotation(Quat::from_rotation_y(g.r(0.0, TAU))).with_scale(Vec3::splat(r));
        commands.spawn((Name::new("валун"), Mesh3d(rocks[g.n(rocks.len())].clone()), mat.clone(), tf, ChildOf(root)));
        if r > 0.35 {
            commands.spawn((Name::new("валун"), ground(Collider::sphere(r * 0.85)), Transform::from_translation(origin + q)));
        }
    });
    put(&mut commands, &mut g, 230, 0.45, 0.5, Vec2::new(52.0, 38.0), &mut |commands, g, p| {
        let tf = Transform::from_translation(here(p.x, p.y)).with_rotation(Quat::from_rotation_y(g.r(0.0, TAU))).with_scale(Vec3::splat(g.r(0.7, 1.35)));
        commands.spawn((Name::new("папоротник"), Mesh3d(ferns[g.n(ferns.len())].clone()), mat.clone(), tf, range(0.0, 46.0), ChildOf(root)));
    });
    put(&mut commands, &mut g, 60, 0.25, 0.2, Vec2::new(46.0, 34.0), &mut |commands, g, p| {
        let tf = Transform::from_translation(here(p.x, p.y)).with_rotation(Quat::from_rotation_y(g.r(0.0, TAU))).with_scale(Vec3::splat(g.r(0.8, 1.6)));
        commands.spawn((Name::new("грибы"), Mesh3d(mush[g.n(mush.len())].clone()), mat.clone(), tf, range(0.0, 34.0), ChildOf(root)));
    });

    // хижины
    let lamp = |commands: &mut Commands, parent: Entity, p: Vec3, power: f32, far: f32| {
        commands.spawn((PointLight { color: Color::linear_rgb(1.0, 0.56, 0.20), intensity: power, range: far, radius: 0.08, ..default() }, Transform::from_translation(p), ChildOf(parent)));
    };
    for (h, b) in plan::HOUSES.iter().zip(made.houses) {
        let tf = Transform::from_translation(here(h.1.x, h.1.y)).with_rotation(Quat::from_rotation_y(h.2));
        let e = commands.spawn((Name::new("хижина"), Mesh3d(meshes.add(b.mesh)), mat.clone(), tf, ChildOf(root))).id();
        for p in b.lamps {
            lamp(&mut commands, e, p, 9_000.0, 8.0);
        }
        if let Some(p) = b.smoke {
            smoke(&mut commands, &mut meshes, &assets, e, p, 0.42);
        }
        let world = Transform::from_translation(origin) * tf;
        let shape = Collider::compound(b.boxes.iter().map(|(c, s, y)| (*c, Quat::from_rotation_y(*y), Collider::cuboid(s.x, s.y, s.z))).collect());
        commands.spawn((Name::new("хижина"), ground(shape), world));
    }

    // фонари, колодец, лагерь
    let posts = small(made.posts, &mut meshes);
    for (i, (p, yaw)) in plan::POSTS.iter().enumerate() {
        let e = commands.spawn((Name::new("фонарь"), Mesh3d(posts[i % posts.len()].clone()), mat.clone(), Transform::from_translation(here(p.x, p.y)).with_rotation(Quat::from_rotation_y(*yaw)), ChildOf(root))).id();
        lamp(&mut commands, e, props::POST_LAMP, 14_000.0, 10.0);
        commands.spawn((Name::new("фонарь"), ground(Collider::cylinder(0.12, 2.8)), Transform::from_translation(origin + here(p.x, p.y) + Vec3::Y * 1.4)));
    }
    let c = land::CAMP;
    let mut it = made.misc.into_iter();
    let spots = [
        ("вещи", Transform::IDENTITY),
        ("колодец", Transform::from_translation(here(plan::WELL.x, plan::WELL.y)).with_rotation(Quat::from_rotation_y(0.7))),
        ("шатёр", Transform::from_translation(here(c.x - 1.6, c.y - 6.2)).with_rotation(Quat::from_rotation_y(0.25))),
        ("крытая повозка", Transform::from_translation(here(c.x - 7.0, c.y - 3.0)).with_rotation(Quat::from_rotation_y(-0.35))),
        ("крытая повозка", Transform::from_translation(here(c.x + 5.2, c.y - 4.0)).with_rotation(Quat::from_rotation_y(2.5))),
        ("костёр леса", Transform::from_translation(fire_at)),
        ("круг", Transform::from_translation(here(land::RING.x, land::RING.y)).with_rotation(Quat::from_rotation_y(-0.5))),
        ("телега", Transform::from_translation(here(-13.5, 2.2)).with_rotation(Quat::from_rotation_y(-0.35))),
        ("гирлянды", Transform::IDENTITY),
        ("старое колесо леса", Transform::from_translation(Vec3::new(plan::WHEEL.x, land.valley(plan::WHEEL) + plan::WHEEL_R * 0.42, plan::WHEEL.y)).with_rotation(Quat::from_rotation_y(-0.18) * Quat::from_rotation_z(0.25))),
        ("просёлок леса", Transform::IDENTITY),
    ];
    for (name, tf) in spots {
        let Some(m) = it.next() else { break };
        commands.spawn((Name::new(name), Mesh3d(meshes.add(m)), mat.clone(), tf, ChildOf(root)));
        let shape = match name {
            "колодец" => Collider::cylinder(1.0, 1.8),
            "шатёр" => Collider::cylinder(2.1, 4.0),
            "крытая повозка" => Collider::cuboid(3.0, 4.6, 1.9),
            "костёр леса" => Collider::cylinder(0.8, 0.9),
            "телега" => Collider::cuboid(2.0, 2.6, 1.6),
            "старое колесо леса" => Collider::cylinder(plan::WHEEL_R * 1.1, plan::WHEEL_R * 0.2),
            _ => continue,
        };
        let mut world = Transform::from_translation(origin) * tf;
        if name == "старое колесо леса" {
            world.rotation *= Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        }
        commands.spawn((Name::new(name), ground(shape), world));
    }
    for l in fences(&land) {
        for w in l.windows(2) {
            let d = w[1] - w[0];
            let tf = Transform::from_translation(origin + (w[0] + w[1]) * 0.5 + Vec3::Y * 0.5).with_rotation(Quat::from_rotation_y((-d.z).atan2(d.x)));
            commands.spawn((Name::new("забор"), ground(Collider::cuboid(d.with_y(0.0).length(), 1.1, 0.1)), tf));
        }
    }
    for i in 2..25 {
        let a = (i as f32 - 0.5) / 26.0 * TAU;
        let q = Quat::from_rotation_y(-0.5) * Vec3::new(a.cos() * 4.1, 0.0, a.sin() * 4.1);
        let p = origin + here(land::RING.x + q.x, land::RING.y + q.z) + Vec3::Y * 0.4;
        commands.spawn((Name::new("круг"), ground(Collider::cylinder(0.42, 0.9)), Transform::from_translation(p)));
    }
    commands.spawn((PointLight { color: Color::linear_rgb(1.0, 0.43, 0.13), intensity: 160.0 * BLENDER_TO_BEVY, range: 18.0, radius: 0.15, ..default() }, Transform::from_translation(fire_at + Vec3::Y * 0.9), ChildOf(root)));
    smoke(&mut commands, &mut meshes, &assets, root, fire_at + Vec3::Y * 1.0, 0.30);

    // твёрдая земля
    let (nx, nz) = (128, 94);
    let p = |i: i32, k: i32| Vec2::new(i as f32 - 64.0, k as f32 - 47.0);
    let pts: Vec<Vec3> = (0..=nz).flat_map(|k| (0..=nx).map(move |i| (i, k))).map(|(i, k)| { let q = p(i, k); Vec3::new(q.x, land.h(q), q.y) }).collect();
    let mut faces = vec![];
    for k in 0..nz {
        for i in 0..nx {
            if edge(p(i, k)) < 1.0 {
                let a = (k * (nx + 1) + i) as u32;
                let w = nx as u32 + 1;
                faces.extend([[a, a + w, a + w + 1], [a, a + w + 1, a + 1]]);
            }
        }
    }
    commands.spawn((Name::new("земля леса"), ground(Collider::trimesh(pts, faces)), Transform::from_translation(origin)));

    // воздух
    let quads = |list: &[(Vec3, Vec2, f32, f32)]| {
        let mut s = Sculpt::new(1);
        for (c, size, phase, seed) in list {
            let i = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
                s.pos.push((*c).into());
                s.nor.push([x, y, 0.0]);
                s.col.push([1.0; 4]);
                s.uv.push([*phase, *seed]);
                s.uv1.push((*size).into());
                s.pos.len() as u32 - 1
            });
            s.quad(i[0], i[1], i[2], i[3]);
        }
        s.build()
    };
    let sun = mood::sun_dir();
    let mut g = Rng::new(61);
    let shafts: Vec<_> = [(-15.0, -7.0), (-9.0, -9.0), (-4.0, -12.0), (3.0, -9.0), (9.0, -5.0), (15.0, -8.0), (20.0, -14.0), (24.0, -22.0), (26.5, -30.0), (-21.0, -17.0), (-13.0, -22.0), (-7.0, 4.0), (-24.0, 6.0), (-33.0, 9.0), (6.0, -20.0), (30.0, -36.0)]
        .iter()
        .flat_map(|&(x, z)| {
            let n = 3;
            (0..n).map(|_| { let q = here(x + g.s(2.0), z + g.s(2.0)); (q + sun * 9.0, Vec2::new(g.r(0.35, 1.25), g.r(9.0, 13.0)), g.f(), g.f()) }).collect::<Vec<_>>()
        })
        .collect();
    let mist: Vec<_> = (0..150).filter_map(|_| {
        let p = Vec2::new(g.s(66.0), g.s(50.0));
        let far = (p - Vec2::new(2.0, 2.0)).length();
        (edge(p) < 1.12 && far > 17.0 && (land.off_path(p) > 1.0 || edge(p) > 0.95)).then(|| (Vec3::new(p.x, land.h(p).max(-1.0) + 1.3, p.y), Vec2::new(g.r(6.0, 11.0), g.r(1.7, 3.6)), g.f(), g.f()))
    }).collect();
    let flies: Vec<_> = (0..240).map(|i| {
        let p = Vec2::new(g.s(36.0), g.s(30.0));
        let tiny = i % 3 != 0;
        (here(p.x, p.y) + Vec3::Y * g.r(0.4, if tiny { 5.0 } else { 2.4 }), Vec2::splat(if tiny { g.r(0.012, 0.022) } else { g.r(0.05, 0.085) }), if tiny { 0.5 } else { 0.0 }, g.f())
    }).collect();
    for (i, l) in [shafts, mist, flies].iter().enumerate() {
        commands.spawn((Name::new("воздух"), Mesh3d(meshes.add(quads(l))), MeshMaterial3d(assets.air[i].clone()), Transform::default(), NotShadowCaster, NoFrustumCulling, ChildOf(root)));
    }

    wagons(&mut commands, &mut meshes, &assets, origin, made.wagons);

    commands.insert_resource(assets);
    commands.insert_resource(FairyReady);
    loading.total -= 1;
    info!("сказочный лес: {} деревьев, {} тысяч своих треугольников без деревьев, построен за {:.1} с", trees.len(), own / 1000, start.elapsed().as_secs_f32());
}

fn smoke(commands: &mut Commands, meshes: &mut Assets<Mesh>, a: &FairyAssets, parent: Entity, at: Vec3, k: f32) {
    let mut s = Sculpt::new(2);
    let n = 22;
    for j in 0..n {
        let i = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            s.pos.push([0.0; 3]);
            s.nor.push([x, y, 0.0]);
            s.col.push([1.0; 4]);
            s.uv.push([j as f32 / n as f32, (j as f32 * 0.618 + 0.1).fract()]);
            s.uv1.push([k, 1.0]);
            s.pos.len() as u32 - 1
        });
        s.quad(i[0], i[1], i[2], i[3]);
    }
    commands.spawn((Name::new("дым леса"), Mesh3d(meshes.add(s.build())), MeshMaterial3d(a.air[3].clone()), Transform::from_translation(at), NotShadowCaster, NoFrustumCulling, ChildOf(parent)));
}

fn def(name: &str, title: &str, room: (Vec3, Vec3)) -> HomeDef {
    let t = |v: Vec3| (v.x, v.y, v.z);
    HomeDef { name: name.into(), title: title.into(), shell: String::new(), drives: false, doors: vec![], toggles: vec![], seats: vec![], lights: vec![], items: vec![], fittings: vec![], colliders: vec![], room: vec![(t(room.0), t(room.1))] }
}

/// Два дома на колёсах, их двери, рычаг и всё, что нужно для сцепки.
fn wagons(commands: &mut Commands, meshes: &mut Assets<Mesh>, a: &FairyAssets, origin: Vec3, made: Vec<wagon::Built>) {
    use wagon::*;
    let mat = MeshMaterial3d(a.paint.clone());
    let mut bodies = vec![];
    for (i, b) in made.into_iter().enumerate() {
        let tf = Transform::from_translation(origin + if i == 0 { A } else { B_AWAY });
        let (name, title, long) = if i == 0 { ("fairy_first", "Паровой дом", LONG) } else { ("fairy_second", "Дом-оранжерея", LONG_B) };
        let body = commands.spawn((Name::new(name), house_body(i == 1), tf, Home(def(name, title, (Vec3::new(0.0, FLOOR + 1.3, 0.0), Vec3::new(long * 2.0, 2.75, WIDE * 2.0 - 0.1)))), Side::Forest)).id();
        if i == 0 {
            commands.entity(body).insert(couple::First);
        } else {
            commands.entity(body).insert(Part::Second);
        }
        commands.spawn((Name::new("кузов"), Mesh3d(meshes.add(b.mesh)), mat.clone(), Transform::default(), ChildOf(body)));
        for (c, s) in &b.boxes {
            commands.spawn((house_part(*s), Transform::from_translation(*c), ChildOf(body)));
        }
        for (p, power, far) in &b.lamps {
            commands.spawn((PointLight { color: Color::linear_rgb(1.0, 0.56, 0.20), intensity: *power, range: *far, radius: 0.08, ..default() }, Transform::from_translation(*p), ChildOf(body)));
        }
        for (p, r) in &b.wheels {
            let m = meshes.add(wheel_mesh(*r));
            for sg in [-1.0f32, 1.0] {
                let mut w = commands.spawn((Name::new("колесо"), Mesh3d(m.clone()), mat.clone(), Transform::from_translation(p.with_z(sg * (WIDE + 0.17))), ChildOf(body)));
                if i == 1 {
                    w.insert(Part::Wheel(*r));
                }
                commands.spawn((house_part(Vec3::new(r * 1.4, r * 1.8, 0.2)), Transform::from_translation(p.with_z(sg * (WIDE + 0.17))), ChildOf(body)));
            }
        }
        if let Some(p) = b.smoke {
            smoke(commands, meshes, a, body, p, 0.34);
        }
        bodies.push((body, tf));
    }
    let (first, first_tf) = bodies[0];
    let second = bodies[1].0;

    // боковая дверь первого дома, открыта: заходи
    let (w, h) = (DOOR.width(), DOOR.y1 - DOOR.y0);
    let hinge = Vec3::new(DOOR.x1, FLOOR, WIDE - 0.03);
    let leaf = Vec3::new(-w / 2.0, h / 2.0, 0.0);
    let door = spawn_door(commands, first, first_tf, hinge, leaf, Vec3::new(w - 0.06, h - 0.06, 0.06), 1.95);
    commands.entity(door).insert((Name::new("дверь парового дома"), Side::Forest, Visibility::default())).with_child((Mesh3d(meshes.add(side_door())), mat.clone(), Transform::default()));
    commands.spawn((Spot::Door(door), Reach(1.7), Transform::from_translation(hinge + leaf), ChildOf(first)));
    commands.entity(door).insert(OpenAtStart);

    // двери прохода
    let gate = meshes.add(gate_door());
    for (body, x, is_first) in [(first, LONG - 0.05, true), (second, -LONG_B + 0.05, false)] {
        commands.spawn((Name::new("дверь прохода"), Mesh3d(gate.clone()), mat.clone(), Transform::from_xyz(x, FLOOR, GATE.x0), Visibility::default(), Part::Gate { first: is_first }, ChildOf(body)));
        let (c, s) = couple::leaf_box(x);
        commands.spawn((house_part(s), Transform::from_translation(c), Wall::Leaf { first: is_first }, ChildOf(body)));
    }

    // мостик, гармошка, цепи, огоньки, рычаг
    let mut part = |commands: &mut Commands, name: &str, m: Mesh, tf: Transform, p: Part| commands.spawn((Name::new(name.to_string()), Mesh3d(meshes.add(m)), mat.clone(), tf, Visibility::default(), p, ChildOf(first))).id();
    part(commands, "мостик", bridge(couple::DECK), Transform::from_xyz(EDGE_A, FLOOR, 0.0), Part::Deck);
    part(commands, "гармошка", bellows(), Transform::from_xyz(LONG + 0.01, 0.0, 0.0).with_scale(Vec3::new(0.3, 1.0, 1.0)), Part::Canvas);
    part(commands, "цепи", chains(), Transform::from_xyz(EDGE_A, 0.0, 0.0), Part::Chain);
    let lights = part(commands, "огоньки перехода", passage(couple::SPAN), Transform::from_xyz(LONG, 0.0, 0.0), Part::Lights);
    commands.spawn((PointLight { color: Color::linear_rgb(1.0, 0.60, 0.26), intensity: 0.0, range: 3.4, radius: 0.08, ..default() }, Transform::from_xyz(couple::SPAN / 2.0, FLOOR + 1.85, 0.0), Part::Lights, ChildOf(lights)));
    part(commands, "рычаг сцепки", lever(), Transform::from_translation(LEVER), Part::Lever);
    for (w, c, s) in couple::walls() {
        commands.spawn((house_part(s), Transform::from_translation(c), w, ChildOf(first)));
    }
    let def = ToggleDef { closed: String::new(), open: String::new(), label_open: "Сцепить дома".into(), label_close: "Расцепить дома".into(), at: (0.0, 0.0, 0.0), start_open: false };
    let e = commands.spawn((Toggle { open: false, t: 0.0, nodes: None, def }, couple::Handle, Reach(2.3), Transform::from_translation(LEVER + Vec3::Y * 0.5), Visibility::default(), ChildOf(first))).id();
    commands.entity(e).insert(Spot::Toggle(e));
    commands.queue(open_doors);
}

/// Дверь, открытая с самого начала.
#[derive(Component)]
struct OpenAtStart;

fn open_doors(world: &mut World) {
    let mut q = world.query_filtered::<&mut home_walk::physics::Door, With<OpenAtStart>>();
    for mut d in q.iter_mut(world) {
        d.open = true;
    }
}
