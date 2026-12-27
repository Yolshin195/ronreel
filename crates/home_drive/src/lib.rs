//! Водить дом на колёсах.
//!
//! Кузов — обычное тело `avian3d`, колёса — лучи с пружинами: каждый шаг
//! физики луч ищет землю, пружина держит кузов, а шина отдаёт силы разгона,
//! торможения и бокового сцепления. Настройки машины — в RON ([`VehicleSpec`]).
//!
//! ```ignore
//! app.add_plugins(HomeDrivePlugin);
//! let bus = spawn_vehicle(&mut commands, spec, transform, VehicleLayers::default());
//! // модель — дочерней сценой; узлы wheel_fl… и steering_wheel найдутся сами
//! ```
//!
//! Управление — компонент [`DriveInput`] на машине: его пишет клавиатура,
//! палец, сеть или сценарий. Физику (`PhysicsPlugins`) включает приложение.
//!
//! Посадка: ходьба сажает героя в кресло и ставит машине [`Driver`]; пока он
//! стоит, машина слушается `DriveInput`. Убрали `Driver` — машина сама встаёт
//! на ручник.

pub mod hitch;
pub mod spec;

use avian3d::prelude::*;
use bevy::prelude::*;
pub use hitch::{Coupled, Tow, Towed, WinchGaveUp};
pub use spec::VehicleSpec;

/// Слои столкновений. Биты — как у `home_walk::physics::Layer`:
/// земля 1, дом 2, дверь 4, вещи 8, герой 16.
#[derive(Debug, Clone, Copy)]
pub struct VehicleLayers {
    pub body: CollisionLayers,
    /// Что считают землёй колёса.
    pub ground: LayerMask,
}

pub const WORLD: u32 = 1;
pub const HOUSE: u32 = 2;
pub const DOOR: u32 = 4;
pub const LOOSE: u32 = 8;
pub const PLAYER: u32 = 16;

impl Default for VehicleLayers {
    fn default() -> Self {
        Self {
            body: CollisionLayers::from_bits(HOUSE, WORLD | HOUSE | LOOSE),
            ground: LayerMask(WORLD),
        }
    }
}

/// Чего хочет водитель. Всё от -1 до 1 или от 0 до 1.
#[derive(Component, Default, Debug, Clone, Copy, PartialEq)]
pub struct DriveInput {
    /// Газ; меньше нуля — тормоз, а на месте — задний ход.
    pub gas: f32,
    /// Вправо — плюс.
    pub steer: f32,
    pub brake: f32,
    pub handbrake: bool,
}

/// Кто за рулём.
#[derive(Component, Debug, Clone, Copy)]
pub struct Driver(pub Entity);

/// Состояние колеса.
#[derive(Debug, Clone, Copy, Default)]
pub struct WheelState {
    /// На сколько пружина сжата от свободной длины, м.
    pub compression: f32,
    pub grounded: bool,
    /// Поворот вокруг оси, рад.
    pub spin: f32,
    pub load: f32,
}

/// Машина: настройки и то, что с ней сейчас.
#[derive(Component, Debug, Clone)]
pub struct Vehicle {
    pub spec: VehicleSpec,
    pub ground: LayerMask,
    pub wheels: Vec<WheelState>,
    /// Скорость вперёд, м/с.
    pub speed: f32,
    /// Угол передних колёс, рад (вправо — плюс).
    pub angle: f32,
    throttle: f32,
    braking: f32,
}

impl Vehicle {
    pub fn grounded(&self) -> usize {
        self.wheels.iter().filter(|w| w.grounded).count()
    }
    /// Место в кресле, в координатах мира.
    pub fn seat(&self, name: &str, at: &Transform) -> Option<Vec3> {
        self.spec.seats.get(name).map(|p| at.transform_point(*p))
    }
}

/// Узел модели, который двигается вместе с колесом.
#[derive(Component)]
struct WheelNode {
    index: usize,
    base: Transform,
}

#[derive(Component)]
struct SteeringNode(Quat);

pub struct HomeDrivePlugin;

impl Plugin for HomeDrivePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Coupled>().add_message::<WinchGaveUp>().add_systems(FixedUpdate, (hitch::winch, drive).chain()).add_systems(Update, (find_nodes, turn_nodes).chain());
    }
}

/// Всё, что превращает тело в машину: масса, подвеска, управление.
/// Начало координат тела — на земле под серединой кузова.
pub fn vehicle(spec: VehicleSpec, layers: VehicleLayers) -> impl Bundle {
    let m = spec.mass;
    // момент инерции ящика размером с кузов
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (c, s) in &spec.body {
        lo = lo.min(*c - *s * 0.5);
        hi = hi.max(*c + *s * 0.5);
    }
    let d = hi - lo;
    let inertia = Vec3::new(d.y * d.y + d.z * d.z, d.x * d.x + d.z * d.z, d.x * d.x + d.y * d.y) * m / 12.0;
    (
        RigidBody::Dynamic,
        Mass(m),
        CenterOfMass(spec.center_of_mass.into()),
        AngularInertia::new(inertia),
        // масса задана числом: коробки кузова её не меняют
        (NoAutoMass, NoAutoCenterOfMass, NoAutoAngularInertia),
        // и сразу готовая: у ожившего дома avian ещё шаг помнит массу мебели, и его подбрасывает
        (ComputedMass::new(m), ComputedCenterOfMass(spec.center_of_mass.into()), ComputedAngularInertia::new(inertia)),
        AngularDamping(0.25),
        SleepingDisabled,
        DriveInput::default(),
        Vehicle { wheels: vec![WheelState::default(); spec.wheels.len()], spec, ground: layers.ground, speed: 0.0, angle: 0.0, throttle: 0.0, braking: 0.0 },
    )
}

/// Коробка кузова, которой машина задевает мир.
#[derive(Component)]
pub struct BodyBox;

pub fn spawn_boxes(commands: &mut Commands, body: Entity, spec: &VehicleSpec, layers: VehicleLayers) {
    for (c, s) in &spec.body {
        commands.spawn((
            BodyBox,
            Collider::cuboid(s.x, s.y, s.z),
            layers.body,
            Friction::new(0.35),
            Transform::from_translation(*c),
            ChildOf(body),
        ));
    }
}

/// Поставить машину отдельно от дома: коробка на колёсах для проверок.
pub fn spawn_vehicle(commands: &mut Commands, spec: VehicleSpec, at: Transform, layers: VehicleLayers) -> Entity {
    let e = commands.spawn((Name::new("машина"), at, Visibility::default(), vehicle(spec.clone(), layers))).id();
    spawn_boxes(commands, e, &spec, layers);
    e
}

/// Плавно к цели, не быстрее `rate` в секунду.
fn toward(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from).clamp(-rate * dt, rate * dt)
}

/// Насколько сейчас дадут повернуть руль, рад: на скорости меньше, с прицепом
/// ([`Towed`]) ещё меньше.
pub fn steer_limit(s: &VehicleSpec, speed: f32, pulling: bool) -> f32 {
    let side = s.steering.max_side_accel * if pulling { 0.7 } else { 1.0 };
    let calm = (s.wheelbase().max(0.5) * side / (speed * speed).max(0.5)).atan();
    let max = s.steering.max_angle.to_radians().min(calm);
    if !pulling {
        return max;
    }
    let (run, crawl) = hitch::TOW_STEER;
    max.min(crawl + (run - crawl) * ((speed.abs() - 2.5) / 2.0).clamp(0.0, 1.0))
}

/// Подвеска, мотор, тормоза и шины. Идёт с шагом физики.
#[allow(clippy::type_complexity)]
fn drive(
    time: Res<Time>,
    gravity: Res<Gravity>,
    rays: SpatialQuery,
    (towed, drivers): (Query<&Towed>, Query<(), With<Driver>>),
    mut q: Query<(Entity, &RigidBody, &mut Vehicle, &DriveInput, Has<Driver>, Forces)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let g = gravity.0;
    // кого тянут и что сейчас делает тот, кто тянет
    let leads: Vec<(Entity, hitch::Lead)> = towed
        .iter()
        .map(|t| t.by)
        .filter_map(|e| {
            let (_, body, v, input, driven, f) = q.get(e).ok()?;
            let rolls = body.is_dynamic() && (driven || hitch::driven(e, &towed, &drivers));
            Some((e, hitch::Lead { pos: f.position(), rot: Quat::from(f.rotation()), throttle: if rolls { v.throttle } else { 0.0 }, braking: if rolls { v.braking } else { 0.3 }, handbrake: !rolls || input.handbrake }))
        })
        .collect();
    let winches: Vec<Entity> = towed.iter().filter(|t| !t.tight()).map(|t| t.by).collect();
    let pulls: Vec<Entity> = towed.iter().filter(|t| t.tight()).map(|t| t.by).collect();
    for (me, body, mut v, input, driven, mut f) in &mut q {
        // припаркована намертво
        if !body.is_dynamic() {
            v.speed = 0.0;
            continue;
        }
        let mut input = if driven { *input } else { DriveInput { handbrake: true, brake: 0.3, ..default() } };
        let s = v.spec.clone();
        let (pos, rot) = (f.position(), Quat::from(f.rotation()));
        let up = rot * Vec3::Y;
        let forward = rot * Vec3::X;
        let speed = f.linear_velocity().dot(forward);
        v.speed = speed;

        // --- прицеплена: педали отдаёт передняя, колёса смотрят на крюк
        let tow = towed.get(me).ok();
        let mut follow = None;
        if let Some(t) = tow {
            let lead = leads.iter().find(|l| l.0 == t.by).map(|l| l.1);
            input = default();
            match (t.state, lead) {
                (Tow::Tight, Some(l)) => {
                    input.handbrake = l.handbrake;
                    input.brake = l.braking;
                    // мотор помогает, пока дома идут ровно: в повороте толкать нельзя
                    let straight = forward.dot(l.rot * Vec3::X).max(0.0);
                    input.gas = 0.6 * l.throttle * straight.powi(4);
                }
                // передняя стоит намертво
                (Tow::Tight, None) => input.handbrake = true,
                (Tow::Winch { .. }, _) => {}
            }
            follow = Some(match (t.state, lead) {
                (Tow::Winch { .. }, Some(l)) => {
                    let p = rot.inverse() * (l.pos + l.rot * t.hook - pos);
                    p.z.atan2((p.x - s.steer_axle()).max(0.2))
                }
                // на сцепке передние колёса сами встают по ходу, как у тележки,
                // и задний дом катится за крюком, а не упирается
                _ => {
                    let go = rot.inverse() * f.velocity_at_point(pos + rot * Vec3::X * s.steer_axle());
                    if go.x.abs() > 0.3 { (go.z * go.x.signum()).atan2(go.x.abs()) } else { v.angle }
                }
            });
        }
        let pulling = pulls.contains(&me);
        // пока лебёдка тянет, передний дом стоит как вкопанный
        if winches.contains(&me) {
            input = DriveInput { handbrake: true, brake: 1.0, ..default() };
        }

        // --- педали
        let back = input.gas < 0.0 && speed < 0.6;
        let stop = input.brake.max(if input.gas < 0.0 && !back { -input.gas } else { 0.0 }).max(if input.gas > 0.0 && speed < -0.6 { input.gas } else { 0.0 });
        let gas = if stop > 0.0 { 0.0 } else { input.gas };
        v.throttle = toward(v.throttle, gas, s.engine.response, dt);
        if gas == 0.0 {
            v.throttle = toward(v.throttle, 0.0, s.engine.response * 3.0, dt);
        }
        v.braking = toward(v.braking, stop.clamp(0.0, 1.0), s.brakes.response, dt);
        let limit = if v.throttle >= 0.0 { s.engine.max_speed } else { s.engine.reverse_speed };
        let push = v.throttle * s.engine.force * (1.0 - (speed * v.throttle.signum() / limit).max(0.0)).clamp(0.0, 1.0).sqrt();

        // --- руль: чем быстрее едем, тем меньше угол, чтобы дом не ложился в поворот
        let max = if follow.is_some() { s.steering.max_angle.to_radians() } else { steer_limit(&s, speed, pulling) };
        let rate = s.steering.speed * s.steering.max_angle.to_radians() * if follow.is_some() { 3.0 } else { 1.0 };
        let turn = follow.unwrap_or(input.steer.clamp(-1.0, 1.0) * max).clamp(-max, max);
        v.angle = toward(v.angle, turn, rate, dt).clamp(-max.max(v.angle.abs() - rate * dt), max.max(v.angle.abs() - rate * dt));

        // --- пружины
        let n = s.wheels.len() as f32;
        let share = s.mass / n;
        let w0 = std::f32::consts::TAU * s.suspension.frequency;
        let k = share * w0 * w0;
        let c = 2.0 * s.suspension.damping * share * w0;
        let sag = share * g.length() / k; // настолько пружина сжата в покое
        let filter = SpatialQueryFilter::from_mask(v.ground).with_excluded_entities([me]);
        let mut hits = Vec::with_capacity(s.wheels.len());
        for (i, w) in s.wheels.iter().enumerate() {
            // верх хода подвески; свободная длина подобрана так, что в покое колесо — на своём месте
            let top = pos + rot * (w.at + Vec3::Y * s.suspension.travel);
            let free = s.suspension.travel + sag;
            // сразу три луча: нос, середина и хвост колеса — мягче на стыках
            let mut best: Option<(f32, Vec3, Vec3)> = None;
            for dx in [0.0, 0.5, -0.5] {
                let drop = w.radius * (1.0 - (1.0f32 - dx * dx).sqrt());
                let from = top + forward * (dx * w.radius) + up * w.radius;
                let Some(h) = rays.cast_ray(from, Dir3::new(-up).unwrap_or(Dir3::NEG_Y), free + 2.0 * w.radius, true, &filter) else { continue };
                let len = h.distance - 2.0 * w.radius + drop;
                if h.normal.dot(up) > 0.35 && best.is_none_or(|b| len < b.0) {
                    best = Some((len, from - up * h.distance, h.normal));
                }
            }
            let st = &mut v.wheels[i];
            match best {
                Some((len, at, normal)) if len < free => {
                    // после прыжка пружина не выстреливает: сжатие ограничено
                    st.compression = (free - len).clamp(0.0, sag + 2.0 * s.suspension.travel);
                    st.grounded = true;
                    hits.push(Some((at, normal)));
                }
                _ => {
                    st.compression = 0.0;
                    st.grounded = false;
                    hits.push(None);
                }
            }
        }

        // --- силы колёс
        let drivers = s.wheels.iter().zip(&hits).filter(|(w, h)| w.drive && h.is_some()).count().max(1) as f32;
        let hands = s.wheels.iter().filter(|w| w.hand).count().max(1) as f32;
        let com = s.center_of_mass.y;
        for (i, w) in s.wheels.iter().enumerate() {
            let Some((at, normal)) = hits[i] else {
                v.wheels[i].load = 0.0;
                v.wheels[i].spin += (speed + v.throttle * 4.0 * w.drive as u8 as f32) / w.radius * dt;
                continue;
            };
            let vel = f.velocity_at_point(at);
            // стабилизатор: колесо напротив на той же оси
            let other = s.wheels.iter().position(|o| (o.at.x - w.at.x).abs() < 0.3 && o.at.z * w.at.z < 0.0);
            let roll = other.map(|o| v.wheels[i].compression - v.wheels[o].compression).unwrap_or(0.0) * k * s.suspension.anti_roll;
            let load = (k * v.wheels[i].compression - c * vel.dot(up) + roll).clamp(0.0, share * 45.0);
            v.wheels[i].load = load;
            // вдоль нормали земли, а не кузова: иначе клюнувший носом дом сам разгоняется
            f.apply_force_at_point(normal * load, at);

            // оси колеса на земле
            let yaw = if w.steer { v.angle } else { 0.0 };
            let dir = Quat::from_axis_angle(up, -yaw) * forward;
            let ahead = (dir - normal * dir.dot(normal)).normalize_or_zero();
            let side = ahead.cross(normal);
            let carried = load / g.length().max(0.1);
            // сила, которая остановила бы скольжение за шаг (с запасом), плюс скатывающая
            let hold = |axis: Vec3| -(vel.dot(axis) / dt * 0.32 + g.dot(axis)) * carried;
            // на одном ручнике задние колёса держат и ту долю веса, что стоит на передних
            let parked = input.handbrake && speed.abs() < 0.3;
            let alone = if input.handbrake && w.hand && v.braking < 0.02 && !parked { n / hands } else { 1.0 };
            let grip = s.tyres.grip * load;
            let mut lat = hold(side);
            let brake = v.braking * s.brakes.force / n
                + if parked {
                    // стоящий дом держат все колёса, иначе он за минуты сползает с горки
                    s.brakes.hand_force / n
                } else if input.handbrake && w.hand {
                    s.brakes.hand_force / hands
                } else {
                    0.0
                }
                + if v.throttle.abs() < 0.02 { s.brakes.coast / n } else { 0.0 };
            let mut lon = if w.drive { push / drivers } else { 0.0 };
            lon += (hold(ahead) * alone).clamp(-brake, brake);
            // круг сцепления: на всё сразу шины не хватает
            let total = lon.hypot(lat);
            if total > grip {
                lon *= grip / total;
                lat *= grip / total;
            }
            f.apply_force_at_point(ahead * lon, at + up * (com * 0.25));
            f.apply_force_at_point(side * lat, at + up * (com * s.tyres.side_height));
            v.wheels[i].spin += vel.dot(ahead) / w.radius * dt;
        }
    }
}

/// Найти в модели узлы колёс и руля по именам: и когда догрузилась модель,
/// и когда машиной стал уже стоящий дом.
fn find_nodes(
    mut commands: Commands,
    added: Query<Entity, Added<Name>>,
    new: Query<Entity, Added<Vehicle>>,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform), Without<WheelNode>>,
    parents: Query<&ChildOf>,
    vehicles: Query<&Vehicle>,
) {
    let all = added.iter().chain(new.iter().flat_map(|v| children.iter_descendants(v)));
    for e in all {
        let Ok((name, t)) = nodes.get(e) else { continue };
        let Some(v) = parents.iter_ancestors(e).find_map(|p| vehicles.get(p).ok()) else { continue };
        if let Some(index) = v.spec.wheels.iter().position(|w| w.name == name.as_str()) {
            commands.entity(e).insert(WheelNode { index, base: *t });
        } else if name.as_str() == "steering_wheel" {
            commands.entity(e).insert(SteeringNode(t.rotation));
        }
    }
}

fn turn_nodes(
    parents: Query<&ChildOf>,
    vehicles: Query<&Vehicle>,
    gravity: Option<Res<Gravity>>,
    mut wheels: Query<(Entity, &WheelNode, &mut Transform), Without<SteeringNode>>,
    mut steering: Query<(Entity, &SteeringNode, &mut Transform), Without<WheelNode>>,
) {
    let g = gravity.map(|g| g.0.length()).unwrap_or(9.81);
    let of = |e: Entity| parents.iter_ancestors(e).find_map(|p| vehicles.get(p).ok());
    for (e, w, mut t) in &mut wheels {
        let Some(v) = of(e) else { continue };
        let (s, st) = (&v.spec, &v.wheels[w.index]);
        let sag = g / (std::f32::consts::TAU * s.suspension.frequency).powi(2);
        let y = if st.grounded { st.compression - sag } else { -s.suspension.travel * 0.8 };
        t.translation = w.base.translation + Vec3::Y * y.clamp(-s.suspension.travel, s.suspension.travel * 1.2);
        let yaw = if s.wheels[w.index].steer { -v.angle } else { 0.0 };
        t.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-st.spin) * w.base.rotation;
    }
    for (e, base, mut t) in &mut steering {
        let Some(v) = of(e) else { continue };
        let st = &v.spec.steering;
        t.rotation = base.0 * Quat::from_rotation_y(-v.angle / st.max_angle.to_radians() * st.wheel_turns * std::f32::consts::TAU);
    }
}

/// Камера сзади: куда ей хочется встать и куда смотреть. `back` — поворот
/// вокруг машины мышью, рад. Крен и тряска кузова не передаются.
pub fn chase_view(v: &Vehicle, at: &Transform, back: f32) -> (Vec3, Vec3) {
    let f = at.rotation * Vec3::X;
    let f = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::X);
    let (dist, height) = v.spec.cameras.chase;
    // на скорости камера чуть отстаёт
    let dist = dist + v.speed.abs() * 0.12;
    let eye = at.translation - Quat::from_rotation_y(back) * f * dist + Vec3::Y * height;
    (eye, at.translation + f * 3.0 + Vec3::Y * 1.6)
}

/// Камера из кабины: глаза водителя, `look` — поворот головы (вбок, вверх).
pub fn cab_view(v: &Vehicle, at: &Transform, look: Vec2) -> Transform {
    let rot = at.rotation * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2 + look.x) * Quat::from_rotation_x(look.y);
    Transform::from_translation(at.transform_point(v.spec.cameras.cab)).with_rotation(rot)
}
