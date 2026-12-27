//! Караван: дому с рулём ставят сцепку спереди или сзади, два дома цепляются
//! друг за друга, и между ними можно ходить — и на стоянке, и на ходу.
//!
//! Физика сцепки — в [`home_drive::hitch`]. Здесь то, что видно и нажимается:
//! сами сцепки, лебёдка, мостик от двери одного дома до двери другого и
//! «дом едет сам» ([`Cruise`]), чтобы водитель мог встать и пройти назад.
//!
//! Мостик строится из чисел дома: где дверь и где концы кузова. Поэтому он
//! есть у любого дома с дверью, отдельных моделей не нужно.

use avian3d::prelude::*;
use bevy::prelude::*;
use home_drive::hitch::{couple, uncouple, BALL};
use home_drive::{steer_limit, Coupled, DriveInput, Driver, Tow, Towed, Vehicle, VehicleSpec, WinchGaveUp};
use home_walk::data::HomeDef;
use home_walk::home::{v, Home, Pressed, Reach, Spot};
use home_walk::physics::{Door, Layer};
use home_walk::{Player, PlayerInput};
use dusk_world::road::{Road, Traveller};

use crate::drive::{Awake, Drivable, Driving, Gate, GateKind};
use crate::parts::Parts;

/// От кузова до шара, метры. Между домами — вдвое больше.
pub const GAP: f32 = 1.25;
/// Дальше этого лебёдка не достаёт.
const ROPE: f32 = 12.0;
/// Ширина мостика вдоль борта и полуширина перехода.
const WIDE: f32 = 0.8;
const NECK: f32 = 0.56;
/// Дверь на мостик открывается настежь, к стене.
const FLAT: f32 = 3.0;
/// Быстрее этого дом сам не едет, м/с.
const CALM: f32 = 8.0;

/// Какие сцепки поставлены на дом.
#[derive(Component, Default, Clone, Copy, PartialEq, Debug)]
pub struct Hitches {
    pub front: bool,
    pub rear: bool,
}

/// Мостик у этого дома: из двери можно выйти на ходу.
#[derive(Component)]
pub struct Passage {
    parts: Vec<Entity>,
    /// Запаска и лесенка с задней стенки: на мостике они мешают пройти.
    hidden: Vec<Entity>,
    /// Как дверь открывалась до мостика.
    door: Option<(Entity, f32)>,
}

/// Где у дома ставят сцепку.
#[derive(Component)]
struct HitchSpot {
    home: Entity,
    rear: bool,
}

/// Видимая сцепка: чья, какая и вытянута ли.
#[derive(Component)]
struct HitchLook {
    home: Entity,
    rear: bool,
    long: bool,
}

/// Натянуто между точками двух домов: трос или цепочка.
#[derive(Component)]
struct Stretch {
    a: Vec3,
    to: Entity,
    b: Vec3,
}

/// Короткое сообщение на экране.
#[derive(Resource, Default)]
pub struct Notice {
    pub text: String,
    left: f32,
}

impl Notice {
    pub fn say(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.left = 6.0;
    }
}

/// Дом едет по кольцу сам, водитель может встать.
#[derive(Resource, Default, Debug)]
pub struct Cruise {
    pub car: Option<Entity>,
    /// Место на кольце и в какую сторону едем.
    s: f32,
    sign: f32,
}

#[derive(Resource)]
struct Look {
    wood: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    rope: Handle<Mesh>,
}

pub struct CaravanPlugin;

impl Plugin for CaravanPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Notice>()
            .init_resource::<Cruise>()
            .add_systems(Startup, paint)
            .add_systems(Update, (equip, press, keys, news, dress, name_spots, fade).chain())
            .add_systems(PostUpdate, stretch.before(TransformSystems::Propagate));
    }
}

fn paint(mut commands: Commands, mut mats: ResMut<Assets<StandardMaterial>>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut rope = Parts::default();
    rope.pipe(Vec3::X * -0.5, Vec3::X * 0.5, 0.022);
    commands.insert_resource(Look {
        wood: mats.add(StandardMaterial { base_color: Color::srgb(0.62, 0.40, 0.22), perceptual_roughness: 0.9, ..default() }),
        iron: mats.add(StandardMaterial { base_color: Color::srgb(0.16, 0.17, 0.20), perceptual_roughness: 0.55, metallic: 0.3, ..default() }),
        glow: mats.add(StandardMaterial { base_color: Color::srgb(1.0, 0.8, 0.45), emissive: LinearRgba::rgb(9.0, 5.0, 1.6), ..default() }),
        rope: meshes.add(rope.done().unwrap()),
    });
}

pub fn hook(s: &VehicleSpec) -> Vec3 {
    Vec3::new(s.ends().0 - GAP, BALL, 0.0)
}

pub fn bar(s: &VehicleSpec) -> Vec3 {
    Vec3::new(s.ends().1 + GAP, BALL, 0.0)
}

fn equip(mut commands: Commands, new: Query<(Entity, &Drivable), Added<Drivable>>) {
    for (home, d) in &new {
        commands.entity(home).insert(Hitches::default());
        let (lo, hi) = d.0.ends();
        for (rear, x) in [(true, lo - 0.35), (false, hi + 0.35)] {
            commands.spawn((Name::new("место сцепки"), HitchSpot { home, rear }, Spot::Button(String::new()), Reach(1.9), Transform::from_xyz(x, 0.8, 0.0), Visibility::default(), ChildOf(home)));
        }
    }
}

type Homes<'w, 's> = Query<'w, 's, (Entity, &'static Transform, &'static Drivable, &'static Home, &'static mut Hitches)>;

/// Кто может встать с этой стороны дома: дом и стоит ли у него сцепка.
fn partner(me: Entity, rear: bool, homes: &Homes, towed: &Query<&Towed>, all: &Query<(Entity, &Towed)>) -> Option<(Entity, bool)> {
    let (_, at, d, ..) = homes.get(me).ok()?;
    let mine = at.transform_point(if rear { hook(&d.0) } else { bar(&d.0) });
    homes
        .iter()
        // пока в караване два дома: уже сцепленные третьего не берут
        .filter(|(e, ..)| *e != me && ![me, *e].iter().any(|x| towed.contains(*x) || all.iter().any(|(_, t)| t.by == *x)))
        .filter_map(|(e, t, o, _, h)| {
            let theirs = t.transform_point(if rear { bar(&o.0) } else { hook(&o.0) });
            let (front, back) = if rear { (at, theirs) } else { (t, mine) };
            let lead = if rear { &d.0 } else { &o.0 };
            let p = front.compute_affine().inverse().transform_point3(back);
            let far = mine.distance(theirs);
            let along = (at.rotation * Vec3::X).dot(t.rotation * Vec3::X);
            (far < ROPE && along > 0.5 && p.x < hook(lead).x + 1.2 && p.z.abs() < 6.0).then_some((far, e, if rear { h.front } else { h.rear }))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e, ready)| (e, ready))
}

/// Кто прицеплен с этой стороны: задний дом пары.
fn joined(me: Entity, rear: bool, towed: &Query<&Towed>, all: &Query<(Entity, &Towed)>) -> Option<(Entity, Towed)> {
    if rear { all.iter().find(|(_, t)| t.by == me).map(|(e, t)| (e, *t)) } else { towed.get(me).ok().map(|t| (me, *t)) }
}

/// Подписи у мест сцепки, пока герой рядом.
fn name_spots(
    mut spots: Query<(&HitchSpot, &mut Spot, &mut Transform, &mut Reach), Without<Drivable>>,
    player: Query<&Transform, (With<Player>, Without<HitchSpot>, Without<Drivable>)>,
    homes: Homes,
    towed: Query<&Towed>,
    all: Query<(Entity, &Towed)>,
) {
    let Ok(p) = player.single() else { return };
    for (s, mut spot, mut tf, mut reach) in &mut spots {
        let Ok((_, at, d, def, h)) = homes.get(s.home) else { continue };
        if at.translation.distance(p.translation) > 12.0 {
            continue;
        }
        let pair = joined(s.home, s.rear, &towed, &all);
        let (lo, hi) = d.0.ends();
        // на сцепленных домах — сбоку, чтобы не мешала на мостике
        let (x, z, r) = match (pair.is_some(), s.rear) {
            (true, true) => (lo - 0.8, -1.1, 1.3),
            (true, false) => (hi + 0.8, -1.1, 1.3),
            // дверь на той же стенке: сцепка у левого угла, чтобы E не спорила с дверью
            (false, true) if def.0.doors.first().is_some_and(|d| (d.hinge.0 - lo).abs() < 0.5) => (lo - 0.35, -1.0, 1.7),
            (false, true) => (lo - 0.35, 0.0, 1.9),
            (false, false) => (hi + 0.35, 0.0, 1.9),
        };
        tf.set_if_neq(Transform::from_xyz(x, 0.8, z));
        reach.0 = r;
        let side = if s.rear { "сзади" } else { "спереди" };
        let on = if s.rear { h.rear } else { h.front };
        let label = match pair {
            Some((_, t)) if t.tight() => "Расцепить дома".into(),
            Some(_) => "Остановить лебёдку".into(),
            None if !on => format!("Поставить сцепку {side}"),
            None => match partner(s.home, s.rear, &homes, &towed, &all).and_then(|(e, ready)| Some((homes.get(e).ok()?.3.0.title.clone(), ready))) {
                Some((t, true)) => format!("Сцепить с домом «{t}»"),
                Some((t, false)) => format!("Снять сцепку (у дома «{t}» {} её ещё нет)", if s.rear { "спереди" } else { "сзади" }),
                None => "Снять сцепку".into(),
            },
        };
        if !matches!(&*spot, Spot::Button(l) if *l == label) {
            *spot = Spot::Button(label);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn press(
    mut commands: Commands,
    mut acts: MessageReader<Pressed>,
    spots: Query<&HitchSpot>,
    mut homes: Homes,
    towed: Query<&Towed>,
    all: Query<(Entity, &Towed)>,
    mut say: ResMut<Notice>,
) {
    for Pressed(e) in acts.read() {
        let Ok(s) = spots.get(*e) else { continue };
        if let Some((rear, t)) = joined(s.home, s.rear, &towed, &all) {
            uncouple(&mut commands, rear, &t);
            say.say(if t.tight() { "Расцепились: каждый дом едет сам по себе" } else { "Лебёдка остановлена" });
            continue;
        }
        let Ok((.., h)) = homes.get(s.home) else { continue };
        if (if s.rear { h.rear } else { h.front })
            && let Some((other, true)) = partner(s.home, s.rear, &homes, &towed, &all)
        {
            join(&mut commands, &homes, if s.rear { (s.home, other) } else { (other, s.home) }, &mut say);
            continue;
        }
        let Ok((.., mut h)) = homes.get_mut(s.home) else { continue };
        let on = if s.rear { &mut h.rear } else { &mut h.front };
        *on = !*on;
        say.say(match (*on, s.rear) {
            (true, true) => "Сцепка стоит. Второму дому нужна сцепка спереди, и пусть встанет сзади, не дальше 12 метров",
            (true, false) => "Сцепка стоит. Дому впереди нужна сцепка сзади, подъезжайте к нему не дальше 12 метров",
            _ => "Сцепка снята",
        });
    }
}

fn join(commands: &mut Commands, homes: &Homes, (front, rear): (Entity, Entity), say: &mut Notice) {
    let (Ok(f), Ok(r)) = (homes.get(front), homes.get(rear)) else { return };
    couple(commands, (front, f.1, hook(&f.2.0)), (rear, r.1, bar(&r.2.0)));
    say.say(format!("Лебёдка подтягивает дом «{}»", r.3.0.title));
}

/// `C` за рулём — сцепиться с домом рядом или расцепиться, `G` — дом едет сам.
#[allow(clippy::too_many_arguments)]
fn keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    driving: Res<Driving>,
    homes: Homes,
    towed: Query<&Towed>,
    all: Query<(Entity, &Towed)>,
    road: Option<Res<Road>>,
    mut auto: ResMut<Cruise>,
    mut say: ResMut<Notice>,
) {
    let Some(me) = driving.wheel else { return };
    if keys.just_pressed(KeyCode::KeyC) {
        let Ok((.., h)) = homes.get(me) else { return };
        if let Some((rear, t)) = joined(me, true, &towed, &all).or(joined(me, false, &towed, &all)) {
            uncouple(&mut commands, rear, &t);
            say.say("Расцепились: каждый дом едет сам по себе");
        } else {
            let near = [true, false].map(|rear| partner(me, rear, &homes, &towed, &all).map(|(e, ready)| (e, ready, if rear { h.rear } else { h.front }, rear)));
            match near.into_iter().flatten().max_by_key(|n| n.1 as u8 + n.2 as u8) {
                Some((other, true, true, rear)) => join(&mut commands, &homes, if rear { (me, other) } else { (other, me) }, &mut say),
                Some((_, _, false, rear)) => say.say(format!("Сначала поставьте сцепку {}: выйдите к краю дома и нажмите E", if rear { "сзади" } else { "спереди" })),
                Some((_, false, _, rear)) => say.say(format!("У соседнего дома нет сцепки {}", if rear { "спереди" } else { "сзади" })),
                None => say.say("Рядом нет дома, с которым можно сцепиться: нужен друг за другом, не дальше 12 метров"),
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyG)
        && let (Some(car), Some(road)) = (driving.car, road)
    {
        if auto.car.take().is_some() {
            say.say("Дальше ведёте вы");
            return;
        }
        let Ok((_, at, ..)) = homes.get(car) else { return };
        let s = road.along(at.translation);
        let (p, dir) = road.at(s, 0.0);
        if (p - at.translation).with_y(0.0).length() > 9.0 {
            say.say("Сначала выведите дом на дорогу");
            return;
        }
        *auto = Cruise { car: Some(car), s, sign: if dir.dot(at.rotation * Vec3::X) < 0.0 { -1.0 } else { 1.0 } };
        say.say("Дом едет сам. Можно встать и пройтись, любая клавиша руля вернёт управление");
    }
}

/// На сколько дорога поворачивает за 18 метров вокруг этого места, рад.
fn bend(road: &Road, s: f32) -> f32 {
    let (a, b) = (road.at(s - 9.0, 0.0).1, road.at(s + 9.0, 0.0).1);
    a.cross(b).y.atan2(a.dot(b))
}

/// 1 — шпилька, 0 — обычный поворот.
fn tight(turn: f32) -> f32 {
    ((turn.abs() - 0.7) / 0.5).clamp(0.0, 1.0)
}

/// Где едет караван: своя полоса, а крутые повороты срезает плавно и держится
/// снаружи — длинному составу в них тесно.
fn lane(road: &Road, s: f32, sign: f32) -> Vec3 {
    let turn = bend(road, s);
    let tight = tight(turn);
    // положительный поворот — влево по ходу кольца, наружу — вправо
    let side = (1.45 * sign).lerp(1.2 * turn.signum(), tight);
    (-2..=2).map(|i| road.at(s + i as f32 * 3.0, side).0).sum::<Vec3>() / 5.0
}

/// Держит свою полосу кольца и пропускает попутчиков.
#[allow(clippy::too_many_arguments)]
pub fn cruise(
    mut commands: Commands,
    mut auto: ResMut<Cruise>,
    mut say: ResMut<Notice>,
    state: Res<Driving>,
    input: Res<PlayerInput>,
    road: Option<Res<Road>>,
    vans: Query<(&Transform, &Traveller)>,
    player: Query<&Transform, With<Player>>,
    mut cars: Query<(&Transform, &Vehicle, &mut DriveInput)>,
    towed: Query<&Towed>,
) {
    let (Some(car), Some(road)) = (auto.car, road) else { return };
    let mine = state.car == Some(car);
    if mine && (input.walk != Vec2::ZERO || input.jump) {
        auto.car = None;
        say.say("Дальше ведёте вы");
        return;
    }
    let (Ok((at, v, mut d)), Ok(p)) = (cars.get_mut(car), player.single()) else {
        auto.car = None;
        return;
    };
    if !mine && p.translation.distance(at.translation) > 32.0 {
        // герой отстал: дом останавливается и ждёт
        auto.car = None;
        commands.entity(car).remove::<Driver>();
        say.say("Дом остановился и ждёт вас");
        return;
    }
    let near = |s: f32| road.at(s, 0.0).0.distance_squared(at.translation);
    let s = (-8..=8).map(|i| auto.s + i as f32).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(auto.s);
    auto.s = s;
    let goal = lane(&road, s + auto.sign * (5.5 + v.speed.max(0.0) * 0.9), auto.sign);
    let local = at.compute_affine().inverse().transform_point3(goal.with_y(at.translation.y));
    // попутчик на нашей полосе; встречный в повороте не помеха: он тоже ждал бы нас
    let ours: Vec<Vec3> = (4..19).step_by(2).map(|k| lane(&road, s + auto.sign * k as f32, auto.sign)).collect();
    let stop = vans.iter().any(|(t, _)| ours.iter().any(|p| (*p - t.translation).with_y(0.0).length() < 1.7));
    // к повороту притормаживает заранее: караван шире и тяжелее одного дома
    let top = (0..=10)
        .map(|i| {
            let k = i as f32 * 3.5;
            let turn = bend(&road, s + auto.sign * k).abs();
            let side = 1.25 - 0.55 * tight(turn);
            (side * 18.0 / turn.max(1e-3) + 2.0 * 0.9 * (k - 3.0).max(0.0)).sqrt()
        })
        .fold(CALM, f32::min);
    if std::env::var("WALK_TRACE").is_ok() {
        for (t, v) in vans.iter().filter(|(t, _)| t.translation.distance(at.translation) < 40.0) {
            let q = at.compute_affine().inverse().transform_point3(t.translation);
            println!("фургон {q:.1} {v:?}");
        }
        println!("сам: {:.1} скорость {:.1} цель {local:.1} попутчик {stop} газ {:.2} ручник {} {:?}", at.translation, v.speed, d.gas, d.handbrake, v.grounded());
    }
    // колёса ставит ровно на дугу, которая приведёт к цели
    let rear = Vec3::X * (v.spec.steer_axle() - v.spec.wheelbase());
    let p = (local - rear).with_y(0.0);
    let arc = (2.0 * v.spec.wheelbase() * p.z / p.length_squared().max(1.0)).atan();
    let steer = (arc / steer_limit(&v.spec, v.speed, towed.iter().any(|t| t.by == car))).clamp(-1.0, 1.0);
    // пропускает на горке — держит ручник, а не катится
    if stop {
        let still = v.speed.abs() < 0.6;
        *d = DriveInput { gas: 0.0, steer, brake: if still { 0.0 } else { 1.0 }, handbrake: still };
    } else {
        *d = DriveInput { gas: ((top - v.speed) * 0.7).clamp(-0.8, 0.9), steer, brake: 0.0, handbrake: false };
    }
}

/// Защёлкнулось, не дотянулось или отцепилось.
#[allow(clippy::too_many_arguments)]
fn news(
    mut commands: Commands,
    mut on: MessageReader<Coupled>,
    mut gave_up: MessageReader<WinchGaveUp>,
    mut off: RemovedComponents<Towed>,
    (look, mut meshes): (Res<Look>, ResMut<Assets<Mesh>>),
    homes: Homes,
    (towed, children, names): (Query<(Entity, &Towed)>, Query<&Children>, Query<&Name>),
    passages: Query<(Entity, &Passage)>,
    awake: Query<(), With<Awake>>,
    mut doors: Query<(Entity, &mut Door, &Gate)>,
    mut joints: Query<&mut RevoluteJoint>,
    mut say: ResMut<Notice>,
) {
    if gave_up.read().count() > 0 {
        say.say("Лебёдка не дотянула: что-то мешает. Подъедьте ближе и ровнее");
    }
    let mut hang = |home: Entity, open: Option<f32>| -> Option<(Entity, f32)> {
        let (e, mut d, _) = doors.iter_mut().find(|(_, _, g)| g.home == home && g.kind == GateKind::Entry)?;
        let old = d.open_angle;
        d.open_angle = open.unwrap_or(old.signum() * FLAT);
        if let Ok(mut j) = joints.get_mut(d.joint) {
            let a = d.open_angle;
            *j = j.clone().with_angle_limits(a.min(0.0) - if a < 0.0 { 0.1 } else { 0.0 }, a.max(0.0) + if a > 0.0 { 0.1 } else { 0.0 });
        }
        Some((e, old))
    };
    // кто больше ни с кем не сцеплен, тот без мостика
    let cut = off.read().count() > 0;
    if cut {
        for (home, p) in &passages {
            if towed.iter().any(|(e, t)| t.tight() && (e == home || t.by == home)) {
                continue;
            }
            for e in &p.parts {
                commands.entity(*e).try_despawn();
            }
            for e in &p.hidden {
                commands.entity(*e).try_insert(Visibility::Inherited);
            }
            if let Some((_, old)) = p.door {
                hang(home, Some(old));
            }
            commands.entity(home).remove::<Passage>();
        }
    }
    for c in on.read() {
        let (Ok(f), Ok(r)) = (homes.get(c.front), homes.get(c.rear)) else { continue };
        say.say("Сцепились. Рулит передний дом, между домами можно ходить");
        let (Some(fw), h) = (Way::new(&f.3.0, &f.2.0, true, None), sill(&f.3.0)) else { continue };
        let Some(rw) = Way::new(&r.3.0, &r.2.0, false, h) else { continue };
        for (home, way, spec) in [(c.front, fw, &f.2.0), (c.rear, rw, &r.2.0)] {
            let mut parts = way.build(&mut commands, &look, &mut meshes, home, awake.contains(home));
            if home == c.front {
                // цепочки между перилами двух домов
                let y = h.unwrap_or(1.0) + 0.55;
                let (lo, hi) = (spec.ends().0, r.2.0.ends().1);
                for z in [-NECK, NECK] {
                    for (up, solid) in [(0.4, false), (0.0, true)] {
                        let mut e = commands.spawn((
                            Name::new("цепочка"),
                            Stretch { a: Vec3::new(lo - GAP + 0.3, y + up, z), to: c.rear, b: Vec3::new(hi + GAP - 0.3, y + up, z) },
                            Mesh3d(look.rope.clone()),
                            MeshMaterial3d(look.iron.clone()),
                            Transform::default(),
                            ChildOf(home),
                        ));
                        if solid {
                            e.insert((Collider::cuboid(1.0, 1.0, 0.06), aboard(awake.contains(home))));
                        }
                        parts.push(e.id());
                    }
                }
            }
            let door = hang(home, None);
            let hidden: Vec<Entity> = if home == c.front {
                children.iter_descendants(home).filter(|e| names.get(*e).is_ok_and(|n| n.as_str() == "ladder" || n.starts_with("spare"))).collect()
            } else {
                vec![]
            };
            for e in &hidden {
                commands.entity(*e).insert(Visibility::Hidden);
            }
            commands.entity(home).insert(Passage { parts, hidden, door });
        }
    }
}

/// Слои для деталей дома: на ходу мир задевает только кузов, а человека — всё.
pub fn aboard(moving: bool) -> CollisionLayers {
    if moving { CollisionLayers::new(Layer::House, Layer::Player) } else { Layer::House.group() }
}

/// Сцепки на доме: убрана и сложена или вытянута к соседу.
#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    homes: Query<(Entity, &Drivable, &Hitches)>,
    shown: Query<(Entity, &HitchLook)>,
    cables: Query<(Entity, &ChildOf), (With<Stretch>, With<Cable>)>,
    towed: Query<&Towed>,
    all: Query<(Entity, &Towed)>,
) {
    for (home, d, h) in &homes {
        for rear in [true, false] {
            let on = if rear { h.rear } else { h.front };
            let long = joined(home, rear, &towed, &all).is_some();
            let now = shown.iter().find(|(_, l)| l.home == home && l.rear == rear);
            if now.map(|(_, l)| l.long) == on.then_some(long) {
                continue;
            }
            if let Some((e, _)) = now {
                commands.entity(e).despawn();
            }
            if !on {
                continue;
            }
            let (lo, hi) = d.0.ends();
            let mut iron = Parts::default();
            let mut wood = Parts::default();
            let tf = if rear {
                let len = if long { GAP } else { 0.42 };
                iron.slab(Vec3::new(-0.04, 0.0, 0.0), Vec3::new(0.12, 0.26, 1.1));
                iron.slab(Vec3::new(-len * 0.5, 0.0, 0.0), Vec3::new(len, 0.11, 0.13));
                // подвес к раме: у высоких домов она выше шара
                for z in [-0.4, 0.4] {
                    iron.slab(Vec3::new(0.0, 0.22, z), Vec3::new(0.06, 0.5, 0.09));
                }
                for z in [-0.42, 0.42] {
                    iron.pipe(Vec3::new(-0.06, 0.0, z), Vec3::new(-len * 0.8, 0.0, 0.05 * z.signum()), 0.035);
                }
                // крюк с шаром
                iron.disc(Vec3::new(-len, 0.07, 0.0), 0.1, 0.05);
                iron.pipe(Vec3::new(-len, 0.0, 0.0), Vec3::new(-len, 0.2, 0.0), 0.045);
                Transform::from_xyz(lo, BALL, 0.0)
            } else {
                iron.slab(Vec3::new(0.04, 0.0, 0.0), Vec3::new(0.12, 0.24, 1.2));
                for z in [-0.48, 0.48] {
                    iron.pipe(Vec3::new(0.05, 0.0, z), Vec3::new(GAP - 0.16, 0.0, 0.05 * z.signum()), 0.05);
                }
                iron.pipe(Vec3::new(0.55, 0.0, -0.28), Vec3::new(0.55, 0.0, 0.28), 0.035);
                iron.ring(Vec3::new(GAP, 0.0, 0.0), 0.12, 0.035);
                wood.slab(Vec3::new(0.3, 0.06, 0.0), Vec3::new(0.34, 0.04, 0.5));
                // без соседа дышло поднято и не цепляет дорогу
                Transform::from_xyz(hi, BALL, 0.0).with_rotation(Quat::from_rotation_z(if long { 0.0 } else { 1.35 }))
            };
            let root = commands.spawn((Name::new("сцепка"), HitchLook { home, rear, long }, tf, Visibility::default(), ChildOf(home))).id();
            for (p, m) in [(iron, &look.iron), (wood, &look.wood)] {
                if let Some(mesh) = p.done() {
                    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), Transform::default(), ChildOf(root)));
                }
            }
        }
    }
    // трос лебёдки
    for (rear, t) in &all {
        let has = cables.iter().find(|(_, p)| p.parent() == t.by);
        match (t.state, has) {
            (Tow::Winch { .. }, None) => {
                commands.spawn((Name::new("трос"), Cable, Stretch { a: t.hook, to: rear, b: t.bar }, Mesh3d(look.rope.clone()), MeshMaterial3d(look.iron.clone()), Transform::default(), ChildOf(t.by)));
            }
            (Tow::Tight, Some((e, _))) => commands.entity(e).despawn(),
            _ => {}
        }
    }
    for (e, p) in &cables {
        if !all.iter().any(|(_, t)| t.by == p.parent()) {
            commands.entity(e).despawn();
        }
    }
}

#[derive(Component)]
struct Cable;

/// Трос и цепочки тянутся за домами.
fn stretch(mut ropes: Query<(&Stretch, &ChildOf, &mut Transform)>, homes: Query<&Transform, (With<Drivable>, Without<Stretch>)>) {
    for (s, p, mut t) in &mut ropes {
        let (Ok(a), Ok(b)) = (homes.get(p.parent()), homes.get(s.to)) else { continue };
        let b = a.compute_affine().inverse().transform_point3(b.transform_point(s.b));
        let d = b - s.a;
        *t = Transform::from_translation((s.a + b) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::X, d.normalize_or(Vec3::NEG_X)))
            .with_scale(Vec3::new(d.length().max(0.1), 1.0, 1.0));
    }
}

fn fade(time: Res<Time>, mut n: ResMut<Notice>) {
    if n.left > 0.0 {
        n.left -= time.delta_secs();
        if n.left <= 0.0 {
            n.text.clear();
        }
    }
}

/// Порог входной двери: высота, на которой идёт мостик.
fn sill(h: &HomeDef) -> Option<f32> {
    h.doors.first().map(|d| d.hinge.1 + d.leaf.1 - d.size.1 / 2.0)
}

/// Кусок настила: от `a` до `b` вдоль X, `z` — от и до, на концах своя высота.
#[derive(Debug, Clone, Copy)]
struct Deck {
    a: Vec2,
    b: Vec2,
    z: (f32, f32),
}

/// Перила: стоят на концах отрезка. `gate` — только на ходу (на стоянке там ступеньки).
#[derive(Debug, Clone, Copy)]
struct Rail {
    a: Vec3,
    b: Vec3,
    gate: bool,
}

/// Дорожка от двери дома до сцепки.
#[derive(Debug)]
struct Way {
    decks: Vec<Deck>,
    rails: Vec<Rail>,
    /// Поворотный круг над шаром и ступеньки вниз: только у переднего дома.
    turn: Option<Vec3>,
    stairs: Option<(f32, f32, f32, f32)>,
}

impl Way {
    /// `rear` — к заднему концу дома, `h` — высота перехода (у переднего дома своя).
    fn new(home: &HomeDef, spec: &VehicleSpec, rear: bool, h: Option<f32>) -> Option<Self> {
        let d = home.doors.first()?;
        let c = v(d.hinge) + v(d.leaf);
        let own = sill(home)?;
        let h = h.unwrap_or(own);
        let (lo, hi) = spec.ends();
        let half = spec.body.iter().map(|(c, s)| c.z.abs() + s.z * 0.5).fold(0.0, f32::max);
        let s = if rear { -1.0 } else { 1.0 };
        let end = if rear { lo } else { hi };
        let side = d.size.2 < d.size.0;
        let q = if side && c.z < 0.0 { -1.0 } else { 1.0 };
        let mut decks = vec![];
        let mut rails = vec![];
        let rail = |a: Vec3, b: Vec3| Rail { a, b, gate: false };
        let ordered = |a: f32, b: f32| (a.min(b), a.max(b));
        // вдоль борта — если дверь сбоку или в другом конце дома
        let along = side || (c.x - end).abs() > 1.0;
        let (z0, zo) = if along { let z = if side { c.z.abs() } else { half }; (q * (z + 0.05), q * (z + 0.05 + WIDE)) } else { (-NECK, NECK) };
        let edge = end + s * 0.74;
        if along {
            // ровно у двери, дальше — полого до высоты перехода
            let start = if side { c.x - s * 0.44 } else { c.x + if c.x < 0.0 { -0.66 } else { 0.66 } };
            let flat = if side { c.x + s * 0.44 } else { start + s * 1.0 };
            let z = ordered(z0, zo);
            decks.push(Deck { a: Vec2::new(start, own), b: Vec2::new(flat, own), z });
            decks.push(Deck { a: Vec2::new(flat, own), b: Vec2::new(end, h), z });
            decks.push(Deck { a: Vec2::new(end, h), b: Vec2::new(edge, h), z: ordered(-q * NECK, zo) });
            rails.push(rail(Vec3::new(start, own, zo), Vec3::new(flat, own, zo)));
            rails.push(rail(Vec3::new(flat, own, zo), Vec3::new(end, h, zo)));
            rails.push(rail(Vec3::new(end, h, zo), Vec3::new(edge, h, zo)));
            rails.push(rail(Vec3::new(edge, h, zo), Vec3::new(edge, h, q * NECK)));
            if side {
                rails.push(rail(Vec3::new(start, own, z0), Vec3::new(start, own, zo)));
            } else {
                // площадка у задней двери
                let back = c.x + if c.x < 0.0 { -0.04 } else { 0.04 };
                decks.push(Deck { a: Vec2::new(start, own), b: Vec2::new(back, own), z: ordered(-0.46, z0) });
                rails.push(rail(Vec3::new(start, own, -0.46), Vec3::new(start, own, zo)));
                rails.push(rail(Vec3::new(start, own, -0.46), Vec3::new(back, own, -0.46)));
            }
        } else {
            decks.push(Deck { a: Vec2::new(end, h), b: Vec2::new(edge, h), z: (-NECK, NECK) });
            rails.push(rail(Vec3::new(end, h, NECK), Vec3::new(edge, h, NECK)));
        }
        let tip = end + s * (GAP - 0.03);
        decks.push(Deck { a: Vec2::new(edge, h), b: Vec2::new(tip, h), z: (-NECK, NECK) });
        for z in [-NECK, NECK] {
            rails.push(rail(Vec3::new(edge, h, z), Vec3::new(end + s * (GAP - 0.3), h, z)));
        }
        rails.push(Rail { a: Vec3::new(end, h, -q * NECK), b: Vec3::new(edge, h, -q * NECK), gate: rear });
        Some(Self { decks, rails, turn: rear.then_some(Vec3::new(end + s * GAP, h, 0.0)), stairs: rear.then_some((end, edge, h, -q)) })
    }

    fn build(&self, commands: &mut Commands, look: &Look, meshes: &mut Assets<Mesh>, home: Entity, moving: bool) -> Vec<Entity> {
        let (mut wood, mut iron, mut glow) = (Parts::default(), Parts::default(), Parts::default());
        let mut made = vec![];
        let mut solid = |commands: &mut Commands, c: Collider, t: Transform| {
            let e = commands.spawn((Name::new("мостик"), c, aboard(moving), Friction::new(0.8), t, ChildOf(home))).id();
            made.push(e);
            e
        };
        for d in &self.decks {
            let run = d.b - d.a;
            let len = run.length();
            let r = Quat::from_rotation_z(if run.x < 0.0 { (-run.y).atan2(-run.x) } else { run.y.atan2(run.x) });
            let (mid, wide) = ((d.z.0 + d.z.1) / 2.0, d.z.1 - d.z.0);
            let at = |k: f32, down: f32| {
                let p = d.a.lerp(d.b, k);
                Vec3::new(p.x, p.y, mid) - r * Vec3::Y * down
            };
            solid(commands, Collider::cuboid(len + 0.04, 0.12, wide), Transform::from_translation(at(0.5, 0.06)).with_rotation(r));
            let n = (len / 0.17).round().max(1.0) as usize;
            for i in 0..n {
                wood.turned(at((i as f32 + 0.5) / n as f32, 0.022), Vec3::new(len / n as f32 - 0.018, 0.044, wide), r);
            }
            for z in [d.z.0 + 0.05, d.z.1 - 0.05] {
                iron.turned(at(0.5, 0.08) + Vec3::Z * (z - mid), Vec3::new(len, 0.07, 0.05), r);
            }
        }
        for rail in &self.rails {
            let d = rail.b - rail.a;
            let len = d.length();
            if len < 0.05 {
                continue;
            }
            // коробка держит человека, а видны стойки и две жерди
            let flat = d.with_y(0.0);
            let yaw = Quat::from_rotation_y((-flat.z).atan2(flat.x));
            let r = yaw * Quat::from_rotation_z(d.y.atan2(flat.length()));
            let e = solid(commands, Collider::cuboid(len, 1.0, 0.05), Transform::from_translation(rail.a + d / 2.0 + Vec3::Y * 0.5).with_rotation(r));
            if rail.gate {
                commands.entity(e).insert(OnTheMove);
                if !moving {
                    commands.entity(e).insert(ColliderDisabled);
                }
                iron.pipe(rail.a + Vec3::Y * 0.72, rail.b + Vec3::Y * 0.66, 0.018);
                continue;
            }
            let n = (len / 1.1).ceil() as usize;
            for i in 0..=n {
                let p = rail.a + d * (i as f32 / n as f32);
                iron.pipe(p - Vec3::Y * 0.08, p + Vec3::Y * 0.98, 0.022);
            }
            wood.turned(rail.a + d / 2.0 + Vec3::Y * 1.0, Vec3::new(len + 0.05, 0.05, 0.075), r);
            iron.pipe(rail.a + Vec3::Y * 0.52, rail.b + Vec3::Y * 0.52, 0.016);
        }
        if let Some(t) = self.turn {
            iron.disc(t + Vec3::Y * 0.012, 0.8, 0.03);
            wood.disc(t + Vec3::Y * 0.026, 0.68, 0.02);
            solid(commands, Collider::cylinder(0.8, 0.12), Transform::from_translation(t - Vec3::Y * 0.03));
        }
        if let Some((a, b, h, q)) = self.stairs {
            let n = (h / 0.3).ceil().max(1.0) as usize;
            let (x, wide) = ((a + b) / 2.0, (b - a).abs() - 0.04);
            for i in 0..n - 1 {
                let p = Vec3::new(x, h - (i + 1) as f32 * h / n as f32, q * (NECK + (i as f32 + 0.5) * 0.25));
                wood.slab(p - Vec3::Y * 0.02, Vec3::new(wide, 0.04, 0.24));
                solid(commands, Collider::cuboid(wide, 0.12, 0.27), Transform::from_translation(p - Vec3::Y * 0.06));
            }
            let run = (n - 1) as f32 * 0.25;
            for side in [-1.0, 1.0] {
                let x = x + side * wide * 0.5;
                iron.pipe(Vec3::new(x, h - 0.06, q * NECK), Vec3::new(x, h / n as f32 - 0.06, q * (NECK + run)), 0.025);
            }
        }
        // фонарики по углам перехода
        let lamp = self.rails.iter().rfind(|r| !r.gate).map(|r| r.a);
        if let Some(p) = lamp {
            for z in [-p.z, p.z] {
                let p = Vec3::new(p.x, p.y + 1.16, z);
                glow.slab(p, Vec3::new(0.09, 0.14, 0.09));
                iron.slab(p + Vec3::Y * 0.09, Vec3::new(0.13, 0.03, 0.13));
                iron.pipe(p - Vec3::Y * 0.2, p - Vec3::Y * 0.07, 0.016);
            }
        }
        for (p, m) in [(wood, &look.wood), (iron, &look.iron), (glow, &look.glow)] {
            if let Some(mesh) = p.done() {
                made.push(commands.spawn((Name::new("мостик"), Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), Transform::default(), ChildOf(home))).id());
            }
        }
        if let Some(p) = lamp.filter(|_| self.turn.is_some()) {
            made.push(
                commands
                    .spawn((
                        Name::new("фонарь мостика"),
                        PointLight { color: Color::srgb(1.0, 0.72, 0.38), intensity: 9000.0, range: 6.0, radius: 0.08, ..default() },
                        Transform::from_translation(p.with_z(0.0) + Vec3::Y * 1.5),
                        ChildOf(home),
                    ))
                    .id(),
            );
        }
        made
    }
}

/// Нужно только на ходу: цепочка у ступенек.
#[derive(Component)]
pub struct OnTheMove;

#[cfg(test)]
mod tests {
    use super::*;

    fn home(shell: &str) -> (HomeDef, VehicleSpec) {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/homes");
        let read = |p: String| std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("{p}"));
        let opts = ron::Options::default().with_default_extension(ron::extensions::Extensions::UNWRAP_NEWTYPES);
        (opts.from_str(&read(format!("{root}/{shell}.ron"))).unwrap(), VehicleSpec::parse(&read(format!("{root}/driving/{shell}.ron"))).unwrap())
    }

    /// Настил без дыр от двери до шара у любой пары домов.
    #[test]
    fn way_leads_from_any_door_to_any_other() {
        let all = ["bus", "whale", "bruin", "cricket"];
        for a in all {
            for b in all {
                let (f, r) = (home(a), home(b));
                let h = sill(&f.0);
                for ((home, spec), rear) in [(&f, true), (&r, false)] {
                    let w = Way::new(home, spec, rear, if rear { None } else { h }).unwrap();
                    let d = &home.doors[0];
                    let door = v(d.hinge) + v(d.leaf);
                    // шагаем по настилу мелкой сеткой: дверь и шар должны быть на одном куске пола
                    let on = |x: f32, z: f32| {
                        w.decks.iter().find_map(|d| {
                            let (lo, hi) = (d.a.x.min(d.b.x), d.a.x.max(d.b.x));
                            (x >= lo - 0.02 && x <= hi + 0.02 && z >= d.z.0 && z <= d.z.1).then(|| d.a.y + (d.b.y - d.a.y) * ((x - d.a.x) / (d.b.x - d.a.x)).clamp(0.0, 1.0))
                        })
                    };
                    let step = 0.05;
                    let cell = |x: f32, z: f32| ((x / step).round() as i32, (z / step).round() as i32);
                    let out = if d.size.2 < d.size.0 { door + Vec3::Z * 0.4 } else { door - Vec3::X * 0.35 };
                    let end = if rear { hook(spec) + Vec3::X * 0.1 } else { bar(spec) - Vec3::X * 0.1 };
                    let start = cell(out.x, out.z);
                    let goal = cell(end.x, 0.0);
                    let mut seen = std::collections::HashSet::from([start]);
                    let mut todo = vec![start];
                    while let Some(c) = todo.pop() {
                        let y = on(c.0 as f32 * step, c.1 as f32 * step).unwrap_or_else(|| panic!("{a}→{b}: у двери нет пола {c:?}"));
                        for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let n = (c.0 + d.0, c.1 + d.1);
                            if let Some(y2) = on(n.0 as f32 * step, n.1 as f32 * step)
                                && (y2 - y).abs() < 0.1
                                && seen.insert(n)
                            {
                                todo.push(n);
                            }
                        }
                    }
                    assert!(seen.contains(&goal), "{a}→{b}, передний {rear}: от двери до шара не дойти");
                    for d in &w.decks {
                        let slope = ((d.b.y - d.a.y) / (d.b.x - d.a.x)).abs();
                        assert!(slope < 0.6, "{a}→{b}: круто, {slope:.2}");
                    }
                }
            }
        }
    }
}
