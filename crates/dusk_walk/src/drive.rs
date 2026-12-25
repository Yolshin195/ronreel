//! За рулём: сел в кресло водителя — дом на карте становится машиной, встал —
//! снова стоит намертво, и по нему можно ходить.
//!
//! Едет сам дом со всей мебелью, а не его копия. Пока едем, мебель и вещи
//! закреплены, двери закрыты, тент сложен. Чего нет: ходить по салону на ходу
//! и чтобы незакреплённые вещи каталась от поворотов.

use avian3d::prelude::*;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use dusk_world::road::{Obstacles, Road, Traveller};
use home_drive::{spawn_boxes, vehicle, BodyBox, DriveInput, Driver, HomeDrivePlugin, Vehicle, VehicleLayers, VehicleSpec};
use home_walk::data::SeatKind;
use home_walk::home::{Home, LooseItem, RonText, Spot, SteeringWheel, Toggle};
use home_walk::physics::{Door, Layer};
use home_walk::walk::Seated;
use home_walk::{Player, PlayerInput, Walker};

use crate::view::View;

/// Настройки машины этого дома: `homes/vehicles/<кузов>.ron`.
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

pub struct DrivePlugin;

impl Plugin for DrivePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(HomeDrivePlugin)
            .init_resource::<Driving>()
            // клавиши ходьбы уже собраны в прошлом кадре — и с клавиатуры, и с пальца, и с автопилота
            .add_systems(PreUpdate, steer.after(bevy::input::InputSystems))
            .add_systems(Update, (load_specs, read_specs, take_wheel, park, carry_things, hand_over_wheel, traffic_bodies, tell_traffic).chain());
    }
}

fn load_specs(mut commands: Commands, new: Query<(Entity, &Home), Added<Home>>, server: Res<AssetServer>) {
    for (e, h) in &new {
        commands.entity(e).insert(SpecFile(server.load(format!("homes/vehicles/{}.ron", h.0.shell))));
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
    if view.fly {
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
        let (p, dir) = road.near(t.translation);
        let dir = if dir.dot(f) < 0.0 { -dir } else { dir };
        t.translation = p + dir.cross(Vec3::Y).normalize_or_zero() * 1.45 + Vec3::Y * 0.6;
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
