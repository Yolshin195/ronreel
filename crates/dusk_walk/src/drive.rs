//! За рулём: сел в кресло водителя — дом на карте становится машиной, встал —
//! снова стоит намертво, и по нему можно ходить.
//!
//! Едет сам дом со всей мебелью, а не его копия. Пока едем, мебель и вещи
//! закреплены, двери закрыты, тент сложен. Чего нет: ходить по салону на ходу
//! и чтобы незакреплённые вещи каталась от поворотов.

use avian3d::prelude::*;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use std::collections::VecDeque;
use dusk_world::road::{Obstacles, Road, Traveller};
use home_drive::{spawn_boxes, vehicle, BodyBox, DriveInput, Driver, HomeDrivePlugin, Vehicle, VehicleLayers, VehicleSpec};
use home_walk::data::SeatKind;
use home_walk::home::{Home, LooseItem, RonText, Spot, SteeringWheel, Toggle};
use home_walk::physics::{Door, Layer};
use home_walk::walk::Seated;
use home_walk::{Player, PlayerInput, Walker};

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
    /// Поворот камеры мышью вокруг машины и вверх.
    pub look: Vec2,
    idle: f32,
}

/// Вещь или дверь едет вместе с домом: место в его координатах сейчас и
/// поворот, к которому она идёт (дверь закрывается).
#[derive(Component)]
pub struct Carried(Entity, Transform, Quat);

/// Стоит на ручнике, ждёт, пока совсем остановится.
#[derive(Component, Default)]
struct Parking(f32);

/// Детали, которые нужны только на стоянке.
#[derive(Component)]
struct StowedForDrive;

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
            .add_systems(PreUpdate, steer.after(bevy::input::InputSystems))
            .add_systems(Update, (load_specs, read_specs, take_wheel, park, carry_things, hand_over_wheel, traffic_bodies, tell_traffic).chain());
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

/// Сел за руль или встал.
#[allow(clippy::too_many_arguments)]
fn take_wheel(
    mut commands: Commands,
    seated: Res<Seated>,
    player: Query<Entity, With<Player>>,
    (mut state, view): (ResMut<Driving>, Res<View>),
    mut cars: Query<(&Drivable, &GlobalTransform, Option<&mut Vehicle>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    layers: Query<&CollisionLayers>,
    boxes: Query<(), With<BodyBox>>,
    lights: Query<&Transform, With<PointLight>>,
    spots: Query<&Spot>,
    mut toggles: Query<&mut Toggle>,
    mut doors: Query<(&mut Door, &GlobalTransform)>,
    loose: Query<(Entity, &GlobalTransform), With<LooseItem>>,
) {
    let wanted = seated.0.as_ref().filter(|(s, _)| s.kind == SeatKind::Drive).map(|(_, home)| *home);
    if wanted == state.car {
        return;
    }
    if let Some(old) = state.car.take() {
        commands.entity(old).remove::<Driver>().insert(Parking::default());
        if let Ok(p) = player.single() {
            commands.entity(p).remove::<ColliderDisabled>();
        }
    }
    let (Some(car), Ok(player)) = (wanted, player.single()) else { return };
    let Ok((spec, at, running)) = cars.get_mut(car) else { return };
    state.car = Some(car);
    // водитель сидит внутри коробки кузова: пусть они не толкают друг друга
    commands.entity(player).insert(ColliderDisabled);
    // сзади на стоянке обычно деревья: начинаем сбоку, на ходу камера сама уйдёт за корму
    state.look = if view.third { Vec2::new(1.8, 0.0) } else { Vec2::ZERO };
    state.idle = 10.0;
    commands.entity(car).insert(Driver(player)).remove::<Parking>();
    if running.is_none() {
        let own = VehicleLayers::default();
        commands.entity(car).insert(vehicle(spec.0.clone(), own));
        spawn_boxes(&mut commands, car, &spec.0, own);
    } else {
        commands.entity(car).insert(RigidBody::Dynamic);
    }
    let back = at.affine().inverse();
    for e in children.iter_descendants(car) {
        // на ходу мир задевает только кузов машины, стены и мебель отдыхают
        if layers.contains(e) && !boxes.contains(e) {
            commands.entity(e).insert(CollisionLayers::new(Layer::House, LayerMask::NONE));
        }
        // свет и кресла под тентом остаются на стоянке
        if lights.get(e).is_ok_and(|t| t.translation.y < 2.1 && t.translation.z.abs() > 1.3) {
            commands.entity(e).insert((Visibility::Hidden, StowedForDrive));
        }
        if let Ok(Spot::Seat(s)) = spots.get(e)
            && s.key.starts_with("awning")
        {
            commands.entity(e).despawn();
        }
        if names.get(e).is_ok_and(|n| n.as_str() == "steps") {
            commands.entity(e).insert((Visibility::Hidden, StowedForDrive));
        }
        if let Ok(mut t) = toggles.get_mut(e) {
            t.open = false;
        }
        if let Ok(Spot::Door(d)) = spots.get(e)
            && let Ok((mut door, t)) = doors.get_mut(*d)
        {
            // на ходу петли не нужны: лёгкая дверь на жёсткой петле раскачивает дом
            door.open = false;
            commands.entity(door.joint).insert(JointDisabled);
            let (_, r, p) = (back * t.affine()).to_scale_rotation_translation();
            commands.entity(*d).insert((Carried(car, Transform::from_translation(p).with_rotation(r), Quat::IDENTITY), RigidBodyDisabled));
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
    mut cars: Query<(&mut DriveInput, &mut Transform, &mut LinearVelocity, &mut AngularVelocity)>,
) {
    let Some((mut d, mut t, mut v, mut w)) = state.car.and_then(|c| cars.get_mut(c).ok()) else { return };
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
    }
}

/// Водитель вышел: ручник, и когда дом замер — опять неподвижный дом.
#[allow(clippy::too_many_arguments)]
fn park(
    mut commands: Commands,
    time: Res<Time>,
    mut cars: Query<(Entity, &mut Parking, &mut LinearVelocity, &mut AngularVelocity)>,
    children: Query<&Children>,
    layers: Query<&CollisionLayers>,
    boxes: Query<(), With<BodyBox>>,
    stowed: Query<Entity, With<StowedForDrive>>,
    names: Query<&Name>,
    carried: Query<(Entity, &Carried, Option<&Door>)>,
) {
    for (car, mut p, mut v, mut w) in &mut cars {
        p.0 = if v.length() < 0.12 && w.length() < 0.05 { p.0 + time.delta_secs() } else { 0.0 };
        if p.0 < 0.4 {
            continue;
        }
        v.0 = Vec3::ZERO;
        w.0 = Vec3::ZERO;
        commands.entity(car).remove::<Parking>().insert(RigidBody::Static);
        for e in children.iter_descendants(car) {
            if layers.contains(e) && !boxes.contains(e) {
                commands.entity(e).insert(Layer::House.group());
            }
            if stowed.contains(e) && names.get(e).is_ok_and(|n| n.as_str() == "steps") {
                commands.entity(e).insert(Visibility::Inherited).remove::<StowedForDrive>();
            }
        }
        for (e, c, door) in &carried {
            if c.0 == car {
                if let Some(d) = door {
                    commands.entity(d.joint).remove::<JointDisabled>();
                }
                commands.entity(e).remove::<(Carried, RigidBodyDisabled, ColliderDisabled)>();
            }
        }
    }
}

/// Мелочи на полках едут вместе с домом.
fn carry_things(time: Res<Time>, cars: Query<&Transform, Without<Carried>>, mut things: Query<(&mut Carried, &mut Transform, &mut Position, &mut Rotation)>) {
    for (mut c, mut t, mut p, mut r) in &mut things {
        c.1.rotation = c.1.rotation.slerp(c.2, 1.0 - (-time.delta_secs() * 3.0).exp());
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
