//! Проверка без человека: `WALK_TOUR="x,z;x,z;…"` — герой сам идёт по точкам
//! и пишет в журнал, дошёл ли, `@место` — прыжок, `!имя` — кадр в `WALK_OUT`,
//! `%x,z` — доехать за рулём, `out` — встать,
//! `&x,z` — идти к точке в координатах дома, `v` — сменить вид,
//! `+имя` — кадр на ходу, `e` — действие (сесть, открыть), `^поворот,наклон` —
//! взгляд, `*x,y,z,поворот,наклон` — смотреть со стороны (`*` — вернуться),
//! `#r` — нажать клавишу, `~5` — подождать столько секунд,
//! `<x,z` и `>x,z` — идти к точке в координатах
//! переднего и заднего дома каравана, даже на ходу, `$x,y,z,поворот,наклон` —
//! камера едет рядом с домом под рулём или передним (`$` — вернуться),
//! `[дом,x,z,поворот` — переставить стоящий дом (только для проверок),
//! `]передний,задний` — сразу сцепить два стоящих друг за другом дома,
//! `=файл` — ждать новых точек в файле (для проверки вместе с MCP).

use avian3d::prelude::{Collisions, RigidBodyDisabled, SpatialQuery, SpatialQueryFilter};
use home_walk::physics::Layer;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use dusk_world::road::Traveller;
use home_drive::Vehicle;
use home_walk::data::SeatKind;
use home_walk::home::Home;
use home_walk::walk::{Act, Seated};
use home_walk::{Player, PlayerInput};

use crate::hud::Speed;
use crate::view::View;
use crate::{GoTo, Walk, WalkReady};

#[derive(Debug, Clone, PartialEq)]
pub enum Leg {
    To(Vec2),
    Jump(String),
    Shot(String),
    /// Доехать за рулём: x, z.
    Drive(Vec2),
    /// Встать из-за руля.
    Out,
    /// Идти к точке в координатах первого дома: наружу через дверь, где бы он ни стоял.
    Near(Vec2),
    /// Идти по каравану: задний ли дом и точка в его координатах.
    Aboard(bool, Vec2),
    /// Переставить дом: имя, x, z, поворот в градусах.
    Place(String, f32, f32, f32),
    /// Поставить сцепки двум домам и сцепить.
    Join(String, String),
    /// Камера едет с передним домом.
    Follow(Option<[f32; 5]>),
    /// Сменить вид, как клавишей V.
    View,
    Stride(String),
    Act,
    Listen(String),
    /// Камера со стороны: где, поворот и наклон. `None` — обратно к герою.
    Watch(Option<[f32; 5]>),
    /// Посмотреть: поворот и наклон, градусы.
    Look(f32, f32),
    /// Нажать клавишу-букву.
    Key(char),
    Wait(f32),
}

pub fn parse(s: &str) -> Vec<Leg> {
    s.split(';')
        .filter_map(|p| {
            let p = p.trim();
            if let Some(k) = p.strip_prefix('@') {
                return Some(Leg::Jump(k.into()));
            }
            if let Some(k) = p.strip_prefix('!') {
                return Some(Leg::Shot(k.into()));
            }
            if let Some(k) = p.strip_prefix('#') {
                return k.chars().next().map(Leg::Key);
            }
            if let Some(k) = p.strip_prefix('~') {
                return k.parse().ok().map(Leg::Wait);
            }
            if p == "v" {
                return Some(Leg::View);
            }
            if p == "out" {
                return Some(Leg::Out);
            }
            if let Some(k) = p.strip_prefix('%') {
                let (a, b) = k.split_once(',')?;
                return Some(Leg::Drive(Vec2::new(a.trim().parse().ok()?, b.trim().parse().ok()?)));
            }
            for (c, rear) in [('<', false), ('>', true)] {
                if let Some(k) = p.strip_prefix(c) {
                    let (a, b) = k.split_once(',')?;
                    return Some(Leg::Aboard(rear, Vec2::new(a.trim().parse().ok()?, b.trim().parse().ok()?)));
                }
            }
            if let Some((a, b)) = p.strip_prefix(']').and_then(|k| k.split_once(',')) {
                return Some(Leg::Join(a.trim().into(), b.trim().into()));
            }
            if let Some(k) = p.strip_prefix('[') {
                let (name, rest) = k.split_once(',')?;
                let v: Vec<f32> = rest.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                let [x, z, yaw] = v.try_into().ok()?;
                return Some(Leg::Place(name.trim().into(), x, z, yaw));
            }
            if let Some(k) = p.strip_prefix('$') {
                let v: Vec<f32> = k.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                return Some(Leg::Follow(v.try_into().ok()));
            }
            if let Some(k) = p.strip_prefix('&') {
                let (a, b) = k.split_once(',')?;
                return Some(Leg::Near(Vec2::new(a.trim().parse().ok()?, b.trim().parse().ok()?)));
            }
            if let Some(k) = p.strip_prefix('+') {
                return Some(Leg::Stride(k.into()));
            }
            if let Some(k) = p.strip_prefix('=') {
                return Some(Leg::Listen(k.into()));
            }
            if p == "e" {
                return Some(Leg::Act);
            }
            if let Some(k) = p.strip_prefix('*') {
                let v: Vec<f32> = k.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                return Some(Leg::Watch(v.try_into().ok()));
            }
            let look = p.strip_prefix('^');
            let (a, b) = look.unwrap_or(p).split_once(',')?;
            let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            Some(if look.is_some() { Leg::Look(a, b) } else { Leg::To(Vec2::new(a, b)) })
        })
        .collect()
}

#[derive(Resource)]
struct Tour {
    legs: Vec<Leg>,
    out: String,
    next: usize,
    wait: u32,
    time: f32,
    best: f32,
    failed: u32,
    /// Худший и средний кадр, мс.
    frames: (f32, f32, u32),
    /// Наибольшие наклон дома и скорость.
    tilt: f32,
    top: f32,
    /// `WALK_TRACE=1` — писать каждый кадр езды.
    trace: bool,
    /// Камера, которая едет с домом.
    follow: Option<[f32; 5]>,
    /// Последнее сообщение на экране.
    said: String,
}

pub struct TourPlugin;

impl Plugin for TourPlugin {
    fn build(&self, app: &mut App) {
        let Ok(s) = std::env::var("WALK_TOUR") else { return };
        app.insert_resource(Tour {
            legs: parse(&s),
            out: std::env::var("WALK_OUT").unwrap_or_else(|_| ".".into()),
            next: 0,
            wait: 0,
            time: 0.0,
            best: f32::MAX,
            failed: 0,
            frames: (0.0, 0.0, 0),
            tilt: 0.0,
            top: 0.0,
            trace: std::env::var("WALK_TRACE").is_ok(),
            follow: None,
            said: String::new(),
        })
        .init_resource::<Finger>()
        .add_systems(PreUpdate, press.after(bevy::input::InputSystems))
        .add_systems(PostUpdate, tour)
        .add_systems(Last, count);
    }
}

/// `WALK_COUNT=1` — сколько всего в мире и сколько из этого рисуется.
fn count(
    time: Res<Time<Real>>,
    ready: Res<WalkReady>,
    all: Query<Entity>,
    drawn: Query<(&Mesh3d, &ViewVisibility)>,
    lights: Query<&ViewVisibility, With<PointLight>>,
    meshes: Res<Assets<Mesh>>,
    mut last: Local<f32>,
) {
    let now = time.elapsed_secs();
    if !ready.0 || std::env::var("WALK_COUNT").is_err() || now - *last < 3.0 {
        return;
    }
    if *last == 0.0 {
        println!("под ногами твёрдо через {now:.1} с после запуска");
    }
    *last = now;
    let size = |m: &Mesh3d| meshes.get(&m.0).map_or(0, |m| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3);
    let (mut n, mut seen, mut tris, mut all_tris) = (0, 0, 0, 0);
    for (m, v) in &drawn {
        let t = size(m);
        n += 1;
        all_tris += t;
        if v.get() {
            seen += 1;
            tris += t;
        }
    }
    println!("сущностей {}, сеток {n} ({all_tris} треугольников), в кадре {seen} ({tris}), ламп в кадре {} из {}", all.iter().count(), lights.iter().filter(|v| v.get()).count(), lights.iter().count());
}

/// Клавиша, которую тур нажмёт в начале следующего кадра.
#[derive(Resource, Default)]
struct Finger(Option<KeyCode>);

fn press(mut f: ResMut<Finger>, mut keys: ResMut<ButtonInput<KeyCode>>, mut down: Local<Option<KeyCode>>) {
    if let Some(k) = down.take() {
        keys.release(k);
    }
    if let Some(k) = f.0.take() {
        keys.press(k);
        *down = Some(k);
    }
}

fn key(c: char) -> Option<KeyCode> {
    use KeyCode::*;
    let all = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU,
        KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    all.get((c.to_ascii_lowercase() as usize).checked_sub('a' as usize)?).copied()
}

#[allow(clippy::too_many_arguments)]
fn tour(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut t: ResMut<Tour>,
    ready: Res<WalkReady>,
    walk: Option<Res<Walk>>,
    speed: Res<Speed>,
    mut view: ResMut<View>,
    mut input: ResMut<PlayerInput>,
    player: Query<&Transform, With<Player>>,
    mut go: MessageWriter<GoTo>,
    mut exit: MessageWriter<AppExit>,
    mut cam: Query<&mut Camera, With<crate::view::WalkCamera>>,
    (hits, mut finger, who, names): (Collisions, ResMut<Finger>, Query<Entity, With<Player>>, Query<(Option<&Name>, Option<&ChildOf>, &GlobalTransform)>),
    (cars_at, space, mut acts, homes, mut seated, cars, vans): (Query<&GlobalTransform>, SpatialQuery, MessageWriter<Act>, Query<(Entity, &Home)>, ResMut<Seated>, Query<(&Transform, &Vehicle), Without<Player>>, Query<&Transform, (With<Traveller>, Without<Player>)>),
    (focus, note, specs, things, tows, driving, auto): (Res<home_walk::walk::Focus>, Res<crate::caravan::Notice>, Query<&crate::drive::Drivable>, Query<(Entity, &Transform), (With<avian3d::prelude::RigidBody>, Without<Home>, Without<home_walk::Walker>, Without<Traveller>, Without<ChildOf>)>, Query<(Entity, &home_drive::Towed)>, Res<crate::drive::Driving>, Res<crate::caravan::Cruise>),
) {
    let Ok(mut cam) = cam.single_mut() else { return };
    // между кадрами не рисуем: проверка идёт быстро и без видеокарты
    if std::env::var("WALK_BLIND").is_ok() {
        cam.is_active = false;
    }
    let (true, Some(walk), Ok(p)) = (ready.0, walk, player.single()) else { return };
    if note.text != t.said {
        t.said = note.text.clone();
        println!("на экране: {}", note.text);
    }
    let front = tows.iter().next().map(|(_, t)| t.by).or(driving.car).or(auto.car);
    if let (Some([x, y, z, yaw, pitch]), Some(at)) = (t.follow, front.and_then(|e| cars.get(e).ok())) {
        let turn = at.0.rotation.to_euler(EulerRot::YXZ).0;
        view.fly = true;
        view.at = at.0.transform_point(Vec3::new(x, y, z));
        view.gaze = Some((yaw.to_radians() + turn, pitch.to_radians()));
    }
    let Some(leg) = t.legs.get(t.next).cloned() else {
        t.wait += 1;
        if t.wait == 10 {
            let (worst, sum, n) = t.frames;
            println!("итог: не дошёл {} раз, кадр в среднем {:.0} мс, худший {:.0} мс, физика {:.2} мс, наклон дома до {:.0}°, до {:.0} км/ч", t.failed, sum / n.max(1) as f32, worst, speed.physics, t.tilt, t.top);
            exit.write(if t.failed == 0 { AppExit::Success } else { AppExit::error() });
        }
        return;
    };
    let now = t.next;
    let leg = match leg {
        Leg::Near(to) => {
            let Some(at) = homes.iter().filter_map(|(e, _)| cars_at.get(e).ok()).min_by(|a, b| a.translation().distance(p.translation).total_cmp(&b.translation().distance(p.translation))) else { return };
            let g = at.transform_point(Vec3::new(to.x, 0.0, to.y));
            t.legs[now] = Leg::To(Vec2::new(g.x, g.z));
            t.legs[now].clone()
        }
        l => l,
    };
    let ms = real.delta_secs() * 1000.0;
    t.frames = (t.frames.0.max(ms), t.frames.1 + ms, t.frames.2 + 1);
    if t.trace && ms > 200.0 {
        println!("долгий кадр {ms:.0} мс у {:.0}, шаг {now}", p.translation);
    }
    let done = match &leg {
        Leg::Jump(k) => {
            view.leaving = true;
            view.photo = 0.0;
            if let Some(n) = walk.0.find(k) {
                go.write(GoTo(n));
            }
            true
        }
        Leg::Look(yaw, pitch) => {
            input.yaw = yaw.to_radians();
            input.pitch = pitch.to_radians();
            t.wait += 1;
            t.wait > 20
        }
        Leg::Stride(name) => {
            cam.is_active = true;
            input.walk = Vec2::Y;
            t.wait += 1;
            if t.wait == 14 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{name}.png", t.out)));
            }
            t.wait > 18
        }
        Leg::Listen(file) => {
            if let Ok(more) = std::fs::read_to_string(file)
                && !more.trim().is_empty()
            {
                let _ = std::fs::write(file, "");
                let at = t.next;
                t.legs.splice(at..at, parse(&more));
            }
            return;
        }
        Leg::Act => {
            if t.wait == 0 {
                println!("E: {}", focus.label);
                acts.write(Act);
            }
            t.wait += 1;
            t.wait > 20
        }
        Leg::Watch(v) => {
            view.fly = v.is_some();
            if let Some([x, y, z, yaw, pitch]) = v {
                view.at = Vec3::new(*x, *y, *z);
                view.gaze = Some((yaw.to_radians(), pitch.to_radians()));
            } else {
                view.gaze = None;
            }
            true
        }
        Leg::Follow(v) => {
            t.follow = *v;
            if v.is_none() {
                (view.fly, view.gaze) = (false, None);
            }
            true
        }
        Leg::Aboard(rear, goal) => {
            let Some((e, tow)) = tows.iter().next() else { return };
            let Ok((at, _)) = cars.get(if *rear { e } else { tow.by }) else { return };
            let q = at.compute_affine().inverse().transform_point3(p.translation - Vec3::Y * home_walk::player::FLOAT);
            let d = *goal - Vec2::new(q.x, q.z);
            t.time += time.delta_secs();
            if d.length() < t.best - 0.15 {
                t.best = d.length();
                t.time = 0.0;
            }
            let w = at.rotation * Vec3::new(d.x, 0.0, d.y);
            input.yaw = (-w.x).atan2(-w.z);
            input.walk = Vec2::Y * (d.length() * 1.6).clamp(0.25, 1.0);
            let there = d.length() < 0.22;
            if there || t.time > 4.0 {
                println!("{} {} дома к {goal}: в его координатах {q:.2}, скорость {:.1} м/с", if there { "дошёл внутри" } else { "застрял внутри" }, if *rear { "заднего" } else { "переднего" }, cars.get(tow.by).map_or(0.0, |c| c.1.speed));
                t.failed += !there as u32;
            }
            there || t.time > 4.0
        }
        Leg::Join(a, b) => {
            let find = |n: &String| homes.iter().find(|(_, h)| h.0.name == *n).map(|h| h.0);
            let (Some(a), Some(b)) = (find(a), find(b)) else { return };
            let both = crate::caravan::Hitches { front: true, rear: true };
            let (Ok(fa), Ok(fb)) = (specs.get(a), specs.get(b)) else { return };
            let of = |e: Entity| cars_at.get(e).unwrap().compute_transform();
            commands.entity(a).insert(both);
            commands.entity(b).insert(both);
            home_drive::hitch::couple(&mut commands, (a, &of(a), crate::caravan::hook(&fa.0)), (b, &of(b), crate::caravan::bar(&fb.0)));
            true
        }
        Leg::Place(name, x, z, yaw) => {
            let Some((home, _)) = homes.iter().find(|(_, h)| h.0.name == *name) else { return };
            let old = cars_at.get(home).unwrap().compute_transform();
            let top = Vec3::new(*x, p.translation.y + 30.0, *z);
            let Some(hit) = space.cast_ray(top, Dir3::NEG_Y, 80.0, true, &SpatialQueryFilter::from_mask([Layer::World])) else {
                println!("под домом «{name}» нет земли");
                t.next += 1;
                t.failed += 1;
                return;
            };
            let new = Transform::from_xyz(*x, top.y - hit.distance + 0.03, *z).with_rotation(Quat::from_rotation_y(yaw.to_radians()));
            let (back, to) = (old.compute_affine().inverse(), new);
            commands.entity(home).insert(new);
            // двери и вещи стоят в мире сами по себе
            for (e, at) in &things {
                let q = back.transform_point3(at.translation);
                if q.abs().cmplt(Vec3::new(5.0, 4.5, 2.6)).all() {
                    commands.entity(e).insert(Transform::from_translation(to.transform_point(q)).with_rotation(to.rotation * old.rotation.inverse() * at.rotation));
                }
            }
            true
        }
        Leg::Key(c) => {
            finger.0 = key(*c);
            true
        }
        Leg::Wait(s) => {
            t.time += time.delta_secs();
            t.time > *s
        }
        Leg::Shot(name) => {
            // машина тем временем стоит на ручнике
            input.walk = Vec2::ZERO;
            input.jump = seated.0.is_some() && auto.car.is_none();
            cam.is_active = true;
            t.wait += 1;
            if t.wait == 12 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{name}.png", t.out)));
            }
            t.wait > 16
        }
        Leg::Near(_) => true,
        Leg::View => {
            view.third = !view.third;
            true
        }
        Leg::Out => {
            if seated.0.is_some() && t.wait == 0 {
                acts.write(Act);
            }
            input.walk = Vec2::ZERO;
            t.wait += 1;
            t.time += time.delta_secs();
            t.time > 5.0
        }
        Leg::Drive(goal) => {
            view.leaving = true;
            view.photo = 0.0;
            // сел в ближайший дом с рулём
            if seated.0.is_none() {
                let near = |e: Entity| cars_at.get(e).map_or(f32::MAX, |g| g.translation().distance(p.translation));
                let Some((home, seat)) = homes
                    .iter()
                    .filter_map(|(e, h)| Some((e, h.0.seats.iter().find(|s| s.kind == SeatKind::Drive)?.clone())))
                    .min_by(|a, b| near(a.0).total_cmp(&near(b.0)))
                else {
                    return;
                };
                if t.trace {
                    // во что упираются коробки машины ещё до старта
                    let at = cars_at.get(home).unwrap();
                    let spec = home_drive::VehicleSpec::parse(&std::fs::read_to_string(format!("assets/homes/driving/{}.ron", homes.get(home).unwrap().1.0.shell)).unwrap()).unwrap();
                    for (c, s) in &spec.body {
                        for i in 0..12 {
                            for k in [-1.0, 1.0] {
                                let x = c.x - s.x * 0.5 + s.x * (i as f32 + 0.5) / 12.0;
                                let p = at.transform_point(Vec3::new(x, c.y - s.y * 0.5 + 0.1, c.z + k * (s.z * 0.5 - 0.1)));
                                let up = space.cast_ray(p, Dir3::Y, s.y, true, &SpatialQueryFilter::from_mask([Layer::World]));
                                let down = space.cast_ray(p, Dir3::NEG_Y, 3.0, true, &SpatialQueryFilter::from_mask([Layer::World]));
                                println!("щуп x {x:.1} борт {k}: вверх {:?} вниз {:?}", up.map(|h| h.distance), down.map(|h| h.distance));
                            }
                        }
                    }
                }
                input.seated = true;
                commands.entity(who.single().unwrap()).insert(RigidBodyDisabled);
                seated.0 = Some((seat, home));
                return;
            }
            let Some((at, car)) = seated.0.as_ref().and_then(|s| cars.get(s.1).ok()) else { return };
            let local = at.compute_affine().inverse().transform_point3(Vec3::new(goal.x, at.translation.y, goal.y));
            let d = Vec2::new(local.x, local.z);
            t.time += time.delta_secs();
            if d.length() < t.best - 0.3 {
                t.best = d.length();
                t.time = 0.0;
            }
            // за попутчиком — не ближе двух корпусов
            let close = crate::drive::blocked(at, vans.iter());
            if close {
                t.time = 0.0;
            }
            input.walk = crate::drive::hands(local, car.speed, close, f32::MAX);
            let up = (at.rotation * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees();
            t.tilt = t.tilt.max(up);
            if t.trace {
                let loads: Vec<_> = car.wheels.iter().map(|w| w.load.round()).collect();
                for c in hits.iter().filter(|c| c.is_touching()) {
                    let of = |e: Entity, b: Option<Entity>| b.is_some_and(|b| cars.contains(b)).then_some(e);
                    let other = match (of(c.collider1, c.body1), of(c.collider2, c.body2)) {
                        (Some(_), None) => c.collider2,
                        (None, Some(_)) => c.collider1,
                        (Some(_), Some(_)) => c.collider1,
                        _ => continue,
                    };
                    let mut line = String::new();
                    let mut at = Some(other);
                    while let Some(e) = at {
                        let (n, p, t) = names.get(e).unwrap();
                        line += &format!("{} {:.1} < ", n.map_or("?", |n| n.as_str()), t.translation());
                        at = p.map(|p| p.parent());
                    }
                    let deep = c.manifolds.iter().flat_map(|m| m.points.iter().map(|p| p.penetration)).fold(0.0, f32::max);
                    println!("задел {line} на {deep:.2}");
                }
                println!("дом {:.2} крен {up:.1}° скорость {:.1} колёса {loads:?}", at.translation, car.speed);
            }
            t.top = t.top.max(car.speed * 3.6);
            // точка осталась сзади, а впереди следующая — не возвращаемся
            let past = d.x < 0.0 && d.length() < 14.0 && matches!(t.legs.get(now + 1), Some(Leg::Drive(_)));
            let there = d.length() < 4.0 || past;
            if !there && t.time > 5.0 {
                t.failed += 1;
                println!("дом застрял по пути к {goal}: стоит {:.1}, крен {up:.0}°, на земле {} колёс", at.translation, car.grounded());
            }
            there || t.time > 5.0
        }
        Leg::To(goal) => {
            view.leaving = true;
            view.photo = 0.0;
            let d = *goal - Vec2::new(p.translation.x, p.translation.z);
            t.time += time.delta_secs();
            if d.length() < t.best - 0.3 {
                t.best = d.length();
                t.time = 0.0;
            }
            input.yaw = (-d.x).atan2(-d.y);
            input.walk = Vec2::Y;
            input.run = d.length() > 4.0;
            let there = d.length() < 0.45;
            if !there && t.time > 3.0 {
                t.failed += 1;
                // обо что упёрлись: имена от детали к корню
                let about: Vec<String> = who.single().into_iter().flat_map(|e| hits.collisions_with(e).filter(|c| c.is_touching()).map(move |c| if c.collider1 == e { c.collider2 } else { c.collider1 }).collect::<Vec<_>>())
                    .map(|mut e| {
                        let mut line = names.get(e).map(|n| format!("{:.2}", n.2.translation())).unwrap_or_default();
                        while let Ok((n, up, _)) = names.get(e) {
                            line += &format!(" ‹{}", n.map(|n| n.as_str()).unwrap_or("·"));
                            let Some(up) = up else { break };
                            e = up.parent();
                        }
                        line
                    })
                    .collect();
                println!("застрял по пути к {goal}: ноги {:.2}, упёрся: {}", p.translation - Vec3::Y * home_walk::player::FLOAT, about.join("; "));
            } else if there {
                println!("дошёл до {goal}, высота ног {:.2}", p.translation.y - home_walk::player::FLOAT);
            }
            there || t.time > 3.0
        }
    };
    if done {
        t.next += 1;
        t.wait = 0;
        t.time = 0.0;
        t.best = f32::MAX;
        if matches!(leg, Leg::To(_) | Leg::Stride(_) | Leg::Aboard(..)) || (matches!(leg, Leg::Drive(_)) && !matches!(t.legs.get(t.next), Some(Leg::Drive(_)))) {
            input.walk = Vec2::ZERO;
            input.run = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tour_is_read_in_order() {
        assert_eq!(parse("#r;~2.5"), vec![Leg::Key('r'), Leg::Wait(2.5)]);
        assert_eq!(parse("e;*1,2,3,4,5;*"), vec![Leg::Act, Leg::Watch(Some([1.0, 2.0, 3.0, 4.0, 5.0])), Leg::Watch(None)]);
        let t = parse("@town; 1,-2 ;^90,-5;!вид");
        assert_eq!(t, vec![Leg::Jump("town".into()), Leg::To(Vec2::new(1.0, -2.0)), Leg::Look(90.0, -5.0), Leg::Shot("вид".into())]);
    }
}
