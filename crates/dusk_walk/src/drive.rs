//! За рулём: сел в кресло водителя — дом на карте становится машиной, встал —
//! снова стоит намертво, и по нему можно ходить.
//!
//! Едет сам дом со всей мебелью, а не его копия. Пока едем, мебель и вещи
//! закреплены, тент сложен, наружные двери закрыты. По салону можно ходить и на
//! ходу: если дом едет сам ([`crate::caravan::Cruise`]) или рулит кто-то другой.
//! Чего нет: чтобы незакреплённые вещи катались от поворотов.
//!
//! Сцепленные дома ([`crate::caravan`]) просыпаются и встают на ручник вместе.

use avian3d::prelude::*;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use std::collections::VecDeque;
use std::f32::consts::PI;
use dusk_world::road::{Obstacles, Road, Traveller};
use home_drive::{hitch, spawn_boxes, vehicle, BodyBox, Towed, DriveInput, Driver, HomeDrivePlugin, Vehicle, VehicleLayers, VehicleSpec};
use home_walk::data::SeatKind;
use home_walk::home::{Home, LooseItem, Reach, RonText, Spot, SteeringWheel, Toggle};
use home_walk::physics::{Door, Layer};
use home_walk::player::FLOAT;
use home_walk::walk::{Eyes, Seated};
use home_walk::figure::OnFloor;
use home_walk::{Player, PlayerInput, Walker};

use crate::caravan::{aboard, bar, cruise, hook, Cruise, Notice, OnTheMove, Passage};
use crate::view::View;

/// Настройки машины этого дома: `homes/driving/<кузов>.ron`.
#[derive(Component)]
struct SpecFile(Handle<RonText>);

/// Дом умеет ездить.
#[derive(Component)]
pub struct Drivable(pub VehicleSpec);

/// Машина, которую ведут сейчас.
#[derive(Resource, Default)]
pub struct Driving {
    pub car: Option<Entity>,
    /// За чьим рулём сидит герой: у прицепленного дома руль отключён.
    pub wheel: Option<Entity>,
    /// Поворот камеры мышью вокруг машины и вверх.
    pub look: Vec2,
    idle: f32,
}

/// Вещь или дверь едет вместе с домом: место в его координатах сейчас и
/// поворот, к которому она идёт (дверь закрывается).
#[derive(Component)]
pub struct Carried(Entity, Transform, Quat);

/// Дом сейчас машина: колёса, подвеска, вещи закреплены.
#[derive(Component)]
pub struct Awake;

/// Дверь этого дома, которую на ходу держим мы, а не петля.
#[derive(Component, Debug, Clone, Copy)]
pub struct Gate {
    pub home: Entity,
    pub kind: GateKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateKind {
    /// Входная: на ходу открывается, только если за ней мостик.
    Entry,
    Inner,
}

/// Невидимое полотно закрытой двери: едет вместе с домом и держит человека.
#[derive(Component)]
struct Shut {
    door: Entity,
    home: Entity,
}

/// Место «вернуться за руль» из салона, если кабина от него отгорожена.
#[derive(Component)]
struct WayBack(Entity);

/// Стоит на ручнике, ждёт, пока совсем остановится.
#[derive(Component, Default)]
struct Parking(f32);

/// Убрано на время поездки: чей дом и вернётся ли на стоянке.
#[derive(Component)]
struct StowedForDrive {
    home: Entity,
    back: bool,
}

/// Довозит дом по дороге сам: крутит тот же руль, что и клавиши.
#[derive(Resource, Default)]
pub struct Autopilot {
    route: VecDeque<Vec3>,
    best: f32,
    stuck: f32,
    /// Чем кончилась поездка.
    pub done: Option<Result<(), String>>,
}

/// Выезд с поляны заставки по колее на асфальт.
const GLADE: [Vec3; 5] = [Vec3::new(1.05, 0.0, 5.5), Vec3::new(0.6, 0.0, 9.5), Vec3::new(-0.4, 0.0, 13.5), Vec3::new(-3.4, 0.0, 18.2), Vec3::new(-8.0, 0.0, 22.6)];
/// Своя полоса: столько метров вправо от оси.
const LANE: f32 = 1.45;

impl Autopilot {
    /// Поехать к месту: `from` — где дом сейчас, `heading` — куда смотрит носом.
    /// Едет по кольцу до ближайшей к месту точки дороги, в короткую сторону,
    /// если для неё не надо разворачиваться.
    ///
    /// Если место у дальней деревни — с кольца сворачивает на просёлок, из
    /// деревни едет обратно по нему же.
    pub fn go(&mut self, road: &Road, from: Vec3, heading: Vec3, to: Vec3) {
        *self = default();
        let (mut from, mut heading) = (from, heading);
        let last = road.lane.len().saturating_sub(1);
        match (road.on_lane(from), road.on_lane(to)) {
            (Some(a), Some(b)) => {
                let way: Vec<Vec3> = if a <= b { road.lane[a..=b].to_vec() } else { road.lane[b..=a].iter().rev().copied().collect() };
                self.route.extend(way);
                self.best = f32::MAX;
                return;
            }
            (Some(a), None) => {
                self.route.extend(road.lane[..=a].iter().rev());
                (from, heading) = (road.lane[0], road.lane[0] - road.lane[2.min(last)]);
            }
            (None, Some(b)) => {
                self.ring(road, from, heading, road.lane[0]);
                self.route.extend(&road.lane[2.min(last)..=b]);
                return;
            }
            (None, None) => {}
        }
        self.ring(road, from, heading, to);
    }

    fn ring(&mut self, road: &Road, from: Vec3, heading: Vec3, to: Vec3) {
        let (mut from, mut heading) = (from, heading);
        if from.distance(GLADE[0]) < 12.0 {
            self.route.extend(GLADE);
            (from, heading) = (GLADE[4], GLADE[4] - GLADE[3]);
        }
        let (a, b) = (road.along(from), road.along(to));
        let ahead = (b - a).rem_euclid(road.length);
        if ahead.min(road.length - ahead) < 25.0 {
            // почти приехали: круг ради этого не делаем
            self.route.push_back(road.at(b, 0.0).0);
            self.best = f32::MAX;
            return;
        }
        let along = road.at(a, 0.0).1.dot(heading.normalize_or_zero());
        let forward = if along.abs() > 0.3 { along > 0.0 } else { ahead < road.length / 2.0 };
        let (sign, way) = if forward { (1.0, ahead) } else { (-1.0, road.length - ahead) };
        let mut s = 6.0;
        while s < way {
            self.route.push_back(road.at(a + sign * s, LANE * sign).0);
            s += 4.0;
        }
        self.route.push_back(road.at(b, LANE * sign).0);
        self.best = f32::MAX;
    }

    pub fn active(&self) -> bool {
        !self.route.is_empty()
    }

    pub fn stop(&mut self) {
        self.route.clear();
    }
}

/// Руль и газ (вправо, вперёд), чтобы попасть в точку `p` в координатах машины.
pub fn hands(p: Vec3, speed: f32, blocked: bool, top: f32) -> Vec2 {
    let turn = p.z.atan2(p.x);
    let want = if turn.abs() > 0.5 { 3.0 } else if turn.abs() > 0.12 { 9.0 } else { 14.0 };
    let gas = match f32::min(want, top) {
        _ if blocked => if speed > 0.5 { -1.0 } else { 0.0 },
        want if speed < want => 0.8,
        want if speed > want + 2.0 => -0.4,
        _ => 0.0,
    };
    Vec2::new((turn * 2.6).clamp(-1.0, 1.0), gas)
}

/// Попутчик впереди ближе двух корпусов?
pub fn blocked<'a>(at: &Transform, others: impl Iterator<Item = &'a Transform>) -> bool {
    let back = at.compute_affine().inverse();
    others.map(|t| back.transform_point3(t.translation)).any(|p| p.x > 0.0 && p.x < 19.0 && p.z.abs() < 1.8)
}

fn autopilot(
    time: Res<Time>,
    mut auto: ResMut<Autopilot>,
    state: Res<Driving>,
    mut input: ResMut<PlayerInput>,
    cars: Query<(&Transform, &Vehicle)>,
    vans: Query<&Transform, With<Traveller>>,
) {
    if !auto.active() {
        return;
    }
    let Some((at, car)) = state.car.and_then(|c| cars.get(c).ok()) else { return };
    let back = at.compute_affine().inverse();
    let flat = |p: Vec3| back.transform_point3(p.with_y(at.translation.y));
    // до точки доехали или проскочили её в повороте
    let past = |p: Vec3| p.length() < 4.5 || (p.x < 0.0 && p.length() < 14.0);
    while auto.route.len() > 1 && past(flat(auto.route[0])) {
        auto.route.pop_front();
        auto.best = f32::MAX;
    }
    let p = flat(auto.route[0]);
    let dt = time.delta_secs();
    let blocked = blocked(at, vans.iter());
    if p.length() < auto.best - 0.3 || blocked {
        auto.best = p.length();
        auto.stuck = 0.0;
    }
    auto.stuck += dt;
    // к концу пути — всё тише
    let left = p.length() + 4.0 * (auto.route.len() - 1) as f32;
    let last = auto.route.len() == 1 && (p.length() < 3.0 || p.x < 0.0);
    input.jump = last;
    input.walk = if last { Vec2::ZERO } else { hands(p, car.speed, blocked, (left * 0.45).max(2.5)) };
    if last && car.speed.abs() < 0.3 {
        auto.route.clear();
        auto.done = Some(Ok(()));
    } else if auto.stuck > 8.0 {
        input.walk = Vec2::ZERO;
        auto.route.clear();
        auto.done = Some(Err(format!("дом застрял у {:.0}", at.translation)));
    }
}

pub struct DrivePlugin;

impl Plugin for DrivePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(HomeDrivePlugin)
            .init_resource::<Driving>()
            .init_resource::<Autopilot>()
            .add_systems(PostUpdate, autopilot)
            // клавиши ходьбы уже собраны в прошлом кадре — и с клавиатуры, и с пальца, и с автопилота
            .add_systems(PreUpdate, (steer, cruise).chain().after(bevy::input::InputSystems))
            .add_systems(Update, (load_specs, read_specs, name_gates, take_wheel, rouse, park, unpack, hold_gates, carry_things, ride, hand_over_wheel, traffic_bodies, tell_traffic).chain());
    }
}

fn load_specs(mut commands: Commands, new: Query<(Entity, &Home), Added<Home>>, server: Res<AssetServer>) {
    for (e, h) in new.iter().filter(|(_, h)| h.0.drives) {
        commands.entity(e).insert(SpecFile(server.load(format!("homes/driving/{}.ron", h.0.shell))));
    }
}

fn read_specs(mut commands: Commands, wait: Query<(Entity, &SpecFile)>, texts: Res<Assets<RonText>>, server: Res<AssetServer>) {
    for (e, f) in &wait {
        if let Some(t) = texts.get(&f.0) {
            match VehicleSpec::parse(&t.0) {
                Ok(s) => {
                    commands.entity(e).insert((Drivable(s), TransformInterpolation));
                }
                Err(err) => warn!("настройки машины: {err}"),
            }
            commands.entity(e).remove::<SpecFile>();
        } else if server.load_state(&f.0).is_failed() {
            commands.entity(e).remove::<SpecFile>();
        }
    }
}

/// У дома появились настройки машины: запоминаем, где его двери.
fn name_gates(mut commands: Commands, new: Query<(Entity, &Home), Added<Drivable>>, children: Query<&Children>, spots: Query<&Spot>, doors: Query<&Door>, joints: Query<&RevoluteJoint>) {
    for (home, def) in &new {
        for e in children.iter_descendants(home) {
            if let Ok(Spot::Door(d)) = spots.get(e)
                && let Some(at) = doors.get(*d).ok().and_then(|d| joints.get(d.joint).ok()?.local_anchor1())
            {
                let first = def.0.doors.first().is_some_and(|f| Vec3::new(f.hinge.0, f.hinge.1, f.hinge.2).distance(at) < 0.05);
                commands.entity(*d).insert(Gate { home, kind: if first { GateKind::Entry } else { GateKind::Inner } });
            }
        }
    }
}

/// Сел за руль или встал.
#[allow(clippy::too_many_arguments)]
fn take_wheel(
    mut commands: Commands,
    seated: Res<Seated>,
    mut player: Query<(Entity, &mut Transform, &mut Position, &mut LinearVelocity), (With<Player>, Without<Drivable>)>,
    (mut state, view, auto): (ResMut<Driving>, Res<View>, Res<Cruise>),
    cars: Query<(&Transform, &Drivable, &Home, Option<(&LinearVelocity, &AngularVelocity)>)>,
    towed: Query<&Towed>,
) {
    let wheel = seated.0.as_ref().filter(|(s, _)| s.kind == SeatKind::Drive).map(|(_, home)| *home).filter(|e| cars.contains(*e));
    let car = wheel.filter(|e| !towed.get(*e).is_ok_and(|t| t.tight()));
    if wheel == state.wheel && car == state.car {
        return;
    }
    let Ok((me, mut t, mut p, mut v)) = player.single_mut() else { return };
    if wheel != state.wheel {
        if let Some(old) = state.wheel {
            commands.entity(me).remove::<ColliderDisabled>();
            if let Ok((at, _, home, Some((lin, spin)))) = cars.get(old)
                && lin.length() > 0.5
            {
                // дом едет сам: встаём в салон, а не на дорогу, и уже со скоростью дома
                let floor = home.0.doors.first().map_or(0.0, |d| d.hinge.1);
                let feet = at.compute_affine().inverse().transform_point3(t.translation - Vec3::Y * FLOAT);
                if auto.car.is_some() && feet.y < floor - 0.3 {
                    t.translation = at.transform_point(inside(&home.0)) + Vec3::Y * FLOAT;
                }
                p.0 = t.translation;
                v.0 = lin.0 + spin.cross(t.translation - at.translation);
            }
        }
        if wheel.is_some() {
            // водитель сидит внутри коробки кузова: пусть они не толкают друг друга
            commands.entity(me).insert(ColliderDisabled);
        }
        state.wheel = wheel;
    }
    if car != state.car {
        if let Some(old) = state.car.take()
            && auto.car != Some(old)
        {
            commands.entity(old).remove::<Driver>();
        }
        if let Some(car) = car {
            commands.entity(car).insert(Driver(me));
            // сзади на стоянке обычно деревья: начинаем сбоку, на ходу камера сама уйдёт за корму
            state.look = if view.third && auto.car != Some(car) { Vec2::new(1.8, 0.0) } else { Vec2::ZERO };
            state.idle = 10.0;
        }
        state.car = car;
    }
}

/// Где встать в салоне: в шаге от входной двери.
fn inside(h: &home_walk::data::HomeDef) -> Vec3 {
    let Some(d) = h.doors.first() else { return Vec3::ZERO };
    let c = Vec3::new(d.hinge.0 + d.leaf.0, d.hinge.1, d.hinge.2 + d.leaf.2);
    if d.size.2 < d.size.0 { c - Vec3::Z * c.z.signum() * 0.9 } else { c - Vec3::X * c.x.signum() * 0.9 }
}

/// Дом с водителем, его караван и те, кого тянет лебёдка, становятся машинами.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn rouse(
    mut commands: Commands,
    cars: Query<(Entity, &Drivable, &Transform, &Home, Has<Vehicle>, Has<Awake>, Has<Parking>)>,
    towed: Query<&Towed>,
    pairs: Query<(Entity, &Towed)>,
    drivers: Query<(), With<Driver>>,
    children: Query<&Children>,
    (names, layers, boxes): (Query<&Name>, Query<&CollisionLayers>, Query<(), With<BodyBox>>),
    (lights, outside): (Query<&Transform, With<PointLight>>, Query<(&ChildOf, &Transform), (With<Name>, With<Visibility>, Without<Spot>)>),
    (spots, moving): (Query<&Spot>, Query<(), With<OnTheMove>>),
    mut toggles: Query<&mut Toggle>,
    mut doors: Query<(&mut Door, &GlobalTransform, &Children, Has<Gate>)>,
    leaves: Query<(&Transform, &Collider)>,
    loose: Query<(Entity, &GlobalTransform), (With<LooseItem>, Without<Carried>)>,
) {
    for (car, spec, at, home, running, awake, parking) in &cars {
        let winch = pairs.iter().any(|(e, t)| !t.tight() && (e == car || t.by == car));
        let on = winch || drivers.contains(hitch::leader(car, &towed));
        match (on, awake) {
            (true, true) => {
                if parking {
                    commands.entity(car).remove::<(Parking, hitch::Resting)>();
                }
                continue;
            }
            (false, true) => {
                if !parking {
                    commands.entity(car).insert(Parking::default());
                }
                continue;
            }
            (false, false) => continue,
            (true, false) => {}
        }
        commands.entity(car).insert(Awake).remove::<(Parking, hitch::Resting)>();
        if !running {
            let own = VehicleLayers::default();
            commands.entity(car).insert(vehicle(spec.0.clone(), own));
            spawn_boxes(&mut commands, car, &spec.0, own);
        } else {
            commands.entity(car).insert(RigidBody::Dynamic);
        }
        // кабина отгорожена от салона: назад за руль — из салона
        if let Some(s) = home.0.seats.iter().find(|s| s.kind == SeatKind::Drive && home.0.doors.first().is_some_and(|d| s.exit.1 < d.hinge.1 - 0.3)) {
            let floor = home.0.doors[0].hinge.1;
            let near = home.0.seats.iter().filter(|o| (o.exit.1 - floor).abs() < 0.2).map(|o| o.exit).max_by(|a, b| a.0.total_cmp(&b.0));
            let p = near.map(|p| Vec3::new(p.0, p.1, p.2)).unwrap_or(inside(&home.0));
            commands.spawn((WayBack(car), Spot::Seat(home_walk::data::SeatDef { label: "Вернуться за руль".into(), at: (p.x, p.y, p.z), ..s.clone() }), Reach(1.2), Transform::from_translation(p), ChildOf(car)));
        }
        let back = at.compute_affine().inverse();
        for e in children.iter_descendants(car) {
            // на ходу мир задевает только кузов машины, а стены и мебель держат человека
            if layers.contains(e) && !boxes.contains(e) {
                commands.entity(e).insert(aboard(true));
            }
            if moving.contains(e) {
                commands.entity(e).remove::<ColliderDisabled>();
            }
            // свет и кресла под тентом остаются на стоянке
            if lights.get(e).is_ok_and(|t| t.translation.y < 2.1 && t.translation.z.abs() > 1.3) {
                commands.entity(e).insert((Visibility::Hidden, StowedForDrive { home: car, back: false }));
            }
            if let Ok(Spot::Seat(s)) = spots.get(e)
                && s.key.starts_with("awning")
            {
                commands.entity(e).despawn();
            }
            if names.get(e).is_ok_and(|n| n.as_str() == "steps") {
                commands.entity(e).insert((Visibility::Hidden, StowedForDrive { home: car, back: true }));
            }
            // стол, стулья и пальмы у борта: в дороге убраны, на стоянке снова на местах
            if outside.get(e).is_ok_and(|(p, t)| p.parent() == car && t.translation.y < 0.3 && t.translation.z.abs() > 1.35) {
                commands.entity(e).insert((Visibility::Hidden, StowedForDrive { home: car, back: true }));
                for c in children.iter_descendants(e).filter(|c| layers.contains(*c)) {
                    commands.entity(c).insert(ColliderDisabled);
                }
            }
            if let Ok(mut t) = toggles.get_mut(e) {
                t.open = false;
            }
            if let Ok(Spot::Door(d)) = spots.get(e)
                && let Ok((mut door, t, leaf, gate)) = doors.get_mut(*d)
            {
                // на ходу петли не нужны: лёгкая дверь на жёсткой петле раскачивает дом
                door.open = false;
                commands.entity(door.joint).insert(JointDisabled);
                let (_, r, p) = (back * t.affine()).to_scale_rotation_translation();
                commands.entity(*d).insert((Carried(car, Transform::from_translation(p).with_rotation(r), Quat::IDENTITY), RigidBodyDisabled));
                for l in leaf.iter() {
                    if let Ok((at, shape)) = leaves.get(l) {
                        commands.entity(l).insert(ColliderDisabled);
                        if gate {
                            commands.spawn((Shut { door: *d, home: car }, shape.clone(), aboard(true), Transform::from_translation(p + at.translation), ChildOf(car)));
                        }
                    }
                }
            }
        }
        for (e, t) in &loose {
            let p = back.transform_point3(t.translation());
            if p.abs().cmplt(Vec3::new(4.6, 4.0, 1.3)).all() && p.y > 0.6 {
                let (_, r, p) = (back * t.affine()).to_scale_rotation_translation();
                commands.entity(e).insert((Carried(car, Transform::from_translation(p).with_rotation(r), r), RigidBodyDisabled, ColliderDisabled));
            }
        }
    }
}

/// На ходу дверь слушается сама: закрытая держит, входная открывается только на мостик.
fn hold_gates(
    mut commands: Commands,
    mut gates: Query<(&Gate, &mut Door, &mut Carried)>,
    passages: Query<(), With<Passage>>,
    shut: Query<(Entity, &Shut, Has<ColliderDisabled>)>,
    mut say: ResMut<Notice>,
) {
    for (g, mut d, mut c) in &mut gates {
        if d.open && g.kind == GateKind::Entry && !passages.contains(g.home) {
            d.open = false;
            if say.text.is_empty() {
                say.say("На ходу эта дверь закрыта: за ней дорога");
            }
        }
        let goal = Quat::from_rotation_y(if d.open { d.open_angle } else { 0.0 });
        if c.2 != goal {
            c.2 = goal;
        }
    }
    for (e, s, off) in &shut {
        let open = gates.get(s.door).is_ok_and(|(_, d, _)| d.open);
        if open && !off {
            commands.entity(e).insert(ColliderDisabled);
        } else if !open && off {
            commands.entity(e).remove::<ColliderDisabled>();
        }
    }
}

/// Кто идёт по едущему дому, поворачивает вместе с ним.
fn ride(
    mut input: ResMut<PlayerInput>,
    seated: Res<Seated>,
    mut commands: Commands,
    player: Query<(Entity, &Transform), (With<Player>, Without<Drivable>)>,
    homes: Query<(Entity, &Transform, &Drivable, &LinearVelocity, &AngularVelocity), With<Awake>>,
    mut eyes: Query<&mut Transform, (With<Eyes>, Without<Player>, Without<Drivable>)>,
    mut last: Local<Option<(Entity, Transform)>>,
) {
    let Ok((me, p)) = player.single() else { return };
    let on = match &seated.0 {
        Some((s, _)) if s.kind == SeatKind::Drive => None,
        Some((_, home)) => homes.get(*home).ok(),
        None => homes
            .iter()
            .map(|h| {
                let q = h.1.compute_affine().inverse().transform_point3(p.translation - Vec3::Y * FLOAT);
                let (lo, hi) = h.2.0.ends();
                ((q.x - hi).max(lo - q.x).max(0.0) + (q.z.abs() - 2.1).max(0.0) * 9.0 + (0.2 - q.y).max(0.0) * 9.0 + (q.y - 3.8).max(0.0) * 9.0, h)
            })
            .filter(|(far, _)| *far < crate::caravan::GAP + 0.3)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h),
    };
    // ноги шагают по полу дома, а не вслед за дорогой
    let floor = on.map_or(Vec3::ZERO, |(_, t, _, v, w)| v.0 + w.cross(p.translation - t.translation));
    commands.entity(me).insert(OnFloor(floor));
    let now = on.map(|(e, t, ..)| (e, *t));
    if let (Some((e, t)), Some((was, old))) = (now, *last)
        && e == was
    {
        let yaw = |t: &Transform| t.rotation.to_euler(EulerRot::YXZ).0;
        let d = yaw(&t) - yaw(&old);
        input.yaw += (d + PI).rem_euclid(2.0 * PI) - PI;
        if let Ok(mut eye) = eyes.single_mut() {
            eye.translation = t.transform_point(old.compute_affine().inverse().transform_point3(eye.translation));
        }
    }
    *last = now;
}

/// Клавиши ходьбы становятся рулём и педалями.
fn steer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut state: ResMut<Driving>,
    mut input: ResMut<PlayerInput>,
    view: Res<View>,
    road: Option<Res<Road>>,
    mut third: Local<bool>,
    pairs: Query<(Entity, &Towed)>,
    specs: Query<&Drivable>,
    mut cars: Query<(&mut DriveInput, &mut Transform, &mut LinearVelocity, &mut AngularVelocity)>,
) {
    let Some(me) = state.car else { return };
    let Ok((mut d, mut t, mut v, mut w)) = cars.get_mut(me) else { return };
    if view.fly && view.gaze.is_none() {
        *d = DriveInput { handbrake: true, ..default() };
        return;
    }
    *d = DriveInput { gas: input.walk.y, steer: input.walk.x, brake: 0.0, handbrake: input.jump };
    if *third != view.third {
        *third = view.third;
        if !view.third {
            state.look = Vec2::ZERO;
        }
    }
    // мышь крутит камеру, потом камера сама возвращается
    let m = mouse.delta * 0.0022;
    if m != Vec2::ZERO {
        state.look = Vec2::new(state.look.x - m.x, (state.look.y - m.y).clamp(-0.9, 0.7));
        state.idle = 0.0;
    } else {
        state.idle += time.delta_secs();
        if state.idle > 2.5 && v.length() > 2.0 {
            state.look *= (-time.delta_secs() * 1.8).exp();
        }
    }
    // встанет из-за руля — будет смотреть туда же, куда ехал
    let f = t.rotation * Vec3::X;
    input.yaw = (-f.x).atan2(-f.z);
    // перевернулся, застрял или улетел с обрыва — обратно на дорогу, в свою полосу
    if keys.just_pressed(KeyCode::KeyT)
        && let Some(road) = road
    {
        let (p, dir) = road.back_to(t.translation, f);
        t.translation = p + Vec3::Y * 0.6;
        t.rotation = Quat::from_rotation_y((-dir.z).atan2(dir.x));
        v.0 = Vec3::ZERO;
        w.0 = Vec3::ZERO;
        // прицепленные встают следом, в линию
        let mut last = *t;
        for (a, b) in hitch::train(me, pairs.iter()).windows(2).map(|p| (p[0], p[1])) {
            let (Ok(f), Ok(r), Ok((_, mut t, mut v, mut w))) = (specs.get(a), specs.get(b), cars.get_mut(b)) else { break };
            t.rotation = last.rotation;
            t.translation = last.transform_point(hook(&f.0) - bar(&r.0));
            v.0 = Vec3::ZERO;
            w.0 = Vec3::ZERO;
            last = *t;
        }
    }
}

/// Водитель вышел: ручник, и когда дом замер — опять неподвижный дом.
#[allow(clippy::too_many_arguments)]
fn park(
    mut commands: Commands,
    time: Res<Time>,
    mut cars: Query<(Entity, &mut Parking, &mut LinearVelocity, &mut AngularVelocity, Has<hitch::Resting>)>,
    pairs: Query<(Entity, &Towed)>,
    children: Query<&Children>,
    layers: Query<&CollisionLayers>,
    boxes: Query<(), With<BodyBox>>,
    carried: Query<(Entity, &Carried, Option<(&Door, &Children)>)>,
    (gone, moving): (Query<(Entity, Option<&Shut>, Option<&WayBack>), Or<(With<Shut>, With<WayBack>)>>, Query<(), With<OnTheMove>>),
) {
    for (car, mut p, mut v, mut w, resting) in &mut cars {
        p.0 = if v.length() < 0.12 && w.length() < 0.05 { p.0 + time.delta_secs() } else { 0.0 };
        if p.0 < 0.4 {
            continue;
        }
        // сначала снимаем с дома сцепку и даём физике это заметить
        if !resting && pairs.iter().any(|(e, t)| e == car || t.by == car) {
            commands.entity(car).insert(hitch::Resting);
            p.0 = 0.2;
            continue;
        }
        v.0 = Vec3::ZERO;
        w.0 = Vec3::ZERO;
        commands.entity(car).remove::<(Parking, Awake)>().insert(RigidBody::Static);
        for (e, s, w) in &gone {
            if s.is_some_and(|s| s.home == car) || w.is_some_and(|w| w.0 == car) {
                commands.entity(e).despawn();
            }
        }
        for e in children.iter_descendants(car) {
            if gone.contains(e) {
                continue;
            }
            if layers.contains(e) && !boxes.contains(e) {
                commands.entity(e).insert(aboard(false));
            }
            if moving.contains(e) {
                commands.entity(e).insert(ColliderDisabled);
            }
        }
        for (e, c, door) in &carried {
            if c.0 == car {
                if let Some((d, leaf)) = door {
                    commands.entity(d.joint).remove::<JointDisabled>();
                    for l in leaf.iter() {
                        commands.entity(l).remove::<ColliderDisabled>();
                    }
                }
                commands.entity(e).remove::<(Carried, RigidBodyDisabled, ColliderDisabled)>();
            }
        }
    }
}

/// Дом встал: ступеньки, стол и стулья возвращаются. Пока он сцеплен, на их
/// месте мостик.
fn unpack(mut commands: Commands, stowed: Query<(Entity, &StowedForDrive)>, busy: Query<(), Or<(With<Awake>, With<Passage>)>>, children: Query<&Children>, layers: Query<(), With<CollisionLayers>>) {
    for (e, s) in &stowed {
        if s.back && !busy.contains(s.home) {
            commands.entity(e).insert(Visibility::Inherited).remove::<StowedForDrive>();
            for c in children.iter_descendants(e).filter(|c| layers.contains(*c)) {
                commands.entity(c).remove::<ColliderDisabled>();
            }
        }
    }
}

/// Мелочи на полках едут вместе с домом.
fn carry_things(time: Res<Time>, cars: Query<&Transform, Without<Carried>>, mut things: Query<(&mut Carried, &mut Transform, &mut Position, &mut Rotation)>) {
    for (mut c, mut t, mut p, mut r) in &mut things {
        c.1.rotation = c.1.rotation.slerp(c.2, 1.0 - (-time.delta_secs() * 3.5).exp());
        let Ok(car) = cars.get(c.0) else { continue };
        *t = *car * c.1;
        p.0 = t.translation;
        *r = Rotation::from(t.rotation);
    }
}

/// Чужие машины на дороге твёрдые.
fn traffic_bodies(mut commands: Commands, new: Query<Entity, Added<Traveller>>) {
    for e in &new {
        commands.entity(e).insert((RigidBody::Kinematic, Visibility::default())).with_children(|c| {
            c.spawn((Collider::cuboid(7.4, 2.4, 2.3), Layer::World.group(), Transform::from_xyz(0.0, 1.7, 0.0)));
        });
    }
}

/// ...и пропускают того, кто на дороге.
fn tell_traffic(mut busy: ResMut<Obstacles>, people: Query<&Transform, With<Walker>>, cars: Query<&Transform, With<Vehicle>>) {
    busy.0.clear();
    busy.0.extend(people.iter().map(|t| t.translation));
    for t in &cars {
        busy.0.extend([-3.5, 0.0, 3.5].map(|x| t.transform_point(Vec3::X * x)));
    }
}

/// Руль из `home_walk` крутится от клавиш, а не от колёс: отдаём его машине.
pub fn hand_over_wheel(mut commands: Commands, wheels: Query<Entity, With<SteeringWheel>>, parents: Query<&ChildOf>, cars: Query<(), Added<Vehicle>>) {
    for e in &wheels {
        if parents.iter_ancestors(e).any(|p| cars.contains(p)) {
            commands.entity(e).remove::<SteeringWheel>();
        }
    }
}
