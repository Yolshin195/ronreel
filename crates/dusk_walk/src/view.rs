//! Камера и тело героя. `V` — от третьего или от первого лица, в доме всегда
//! от первого; `F` — облёт без тела. Прогулка начинается с кадра заставки:
//! путник стоит на камне, пока не тронешь клавиши.

use avian3d::prelude::*;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use dusk_world::{DuskAssets, Piece};
use home_walk::home::Home;
use home_walk::physics::Layer;
use home_walk::player::{EYE, FLOAT};
use home_walk::walk::{Eyes, Seated};
use home_walk::{Player, PlayerInput};

use crate::drive::Driving;
use crate::{Walk, WalkReady};
use home_drive::{cab_view, chase_view, Vehicle};

#[derive(Resource, Debug)]
pub struct View {
    /// Кадр заставки: 1 — стоим в нём, 0 — ушли.
    pub photo: f32,
    pub leaving: bool,
    pub third: bool,
    pub fly: bool,
    /// Камера за машиной: где стояла в прошлом кадре.
    pub chase: Option<Vec3>,
    /// Как далеко камера от героя.
    pub back: f32,
    /// Куда долетела свободная камера.
    pub at: Vec3,
    pub now: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { photo: 1.0, leaving: false, third: true, fly: false, chase: None, back: 3.4, at: Vec3::ZERO, now: 0.0 }
    }
}

/// Камера, которой рисуется прогулка.
#[derive(Component)]
pub struct WalkCamera;

/// Тело: ноги и руки качаются по шагам.
#[derive(Component, Default)]
struct Body {
    phase: f32,
    speed: f32,
    yaw: f32,
}

#[derive(Component)]
struct Limb {
    side: f32,
    swing: f32,
}

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .add_systems(Update, (spawn_body, walk_body, swap_traveller).chain())
            // после того, как home_walk прочёл клавиши в Update
            .add_systems(PostUpdate, (keys, fly, place_camera).chain().before(TransformSystems::Propagate));
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    ready: Res<WalkReady>,
    input: Res<PlayerInput>,
    walk: Option<Res<Walk>>,
    cam: Query<&Transform, With<WalkCamera>>,
    mut go: MessageWriter<crate::GoTo>,
    mut view: ResMut<View>,
) {
    for w in wheel.read() {
        view.back = (view.back - w.y.clamp(-1.0, 1.0) * 0.4).clamp(1.6, 9.0);
    }
    if !ready.0 {
        return;
    }
    if input.walk != Vec2::ZERO || input.jump || mouse.just_pressed(MouseButton::Left) || keys.get_just_pressed().next().is_some() {
        view.leaving = true;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        view.third = !view.third;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        view.fly = !view.fly;
        view.at = cam.single().map(|t| t.translation).unwrap_or_default();
    }
    use KeyCode::*;
    for (i, k) in [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6].into_iter().enumerate() {
        if keys.just_pressed(k) && walk.as_ref().is_some_and(|w| i < w.0.starts.len()) {
            view.fly = false;
            go.write(crate::GoTo(i));
        }
    }
}

/// Облёт: ходят клавиши камеры, герой ждёт на месте.
fn fly(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut view: ResMut<View>, mut input: ResMut<PlayerInput>) {
    if !view.fly {
        return;
    }
    let rot = Quat::from_euler(EulerRot::YXZ, input.yaw, input.pitch, 0.0);
    let up = keys.pressed(KeyCode::Space) as i32 - keys.pressed(KeyCode::KeyC) as i32;
    let speed = if input.run { 60.0 } else { 14.0 };
    let d = rot * Vec3::new(input.walk.x, 0.0, -input.walk.y) + Vec3::Y * up as f32;
    view.at += d * speed * time.delta_secs();
    input.walk = Vec2::ZERO;
    input.jump = false;
}

fn spawn_body(
    mut commands: Commands,
    assets: Option<Res<DuskAssets>>,
    player: Query<Entity, With<Player>>,
    body: Query<(), With<Body>>,
) {
    let (Some(a), Ok(player)) = (assets, player.single()) else { return };
    if !body.is_empty() {
        return;
    }
    let part = |name: &str| (Mesh3d(a.piece(name)), MeshMaterial3d(a.material.clone()));
    let root = commands.spawn((Name::new("тело"), Body::default(), Transform::from_xyz(0.0, -FLOAT, 0.0), Visibility::default(), ChildOf(player))).id();
    commands.spawn((part("hero_body"), Transform::default(), ChildOf(root)));
    for s in [-1.0, 1.0] {
        commands.spawn((part("hero_leg"), Limb { side: s, swing: 0.62 }, Transform::from_xyz(s * 0.115, 0.86, 0.0), ChildOf(root)));
        commands.spawn((
            part("hero_arm"),
            Limb { side: -s, swing: 0.45 },
            Transform::from_xyz(s * 0.27, 1.44, 0.0),
            ChildOf(root),
        ));
    }
}

fn walk_body(
    time: Res<Time>,
    input: Res<PlayerInput>,
    player: Query<&LinearVelocity, With<Player>>,
    mut body: Query<(&mut Body, &mut Transform), Without<Limb>>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Body>>,
) {
    let (Ok(v), Ok((mut b, mut t))) = (player.single(), body.single_mut()) else { return };
    let dt = time.delta_secs();
    let flat = Vec2::new(v.x, v.z);
    let speed = flat.length();
    b.speed += (speed - b.speed) * (1.0 - (-dt * 10.0).exp());
    b.phase += b.speed * dt * 2.9;
    if speed > 0.3 {
        let goal = (-flat.x).atan2(-flat.y);
        let d = (goal - b.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        b.yaw += d * (1.0 - (-dt * 12.0).exp());
    } else if b.phase == 0.0 {
        b.yaw = input.yaw;
    }
    let k = (b.speed / 2.6).clamp(0.0, 1.35);
    t.rotation = Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(-0.06 * k);
    t.translation.y = -FLOAT + (b.phase.sin().abs() - 0.5) * 0.045 * k;
    for (l, mut t) in &mut limbs {
        t.rotation = Quat::from_rotation_x(b.phase.sin() * l.side * l.swing * k);
    }
}

/// На кадре заставки стоит сам путник с картинки, дальше вместо него — герой.
fn swap_traveller(view: Res<View>, mut still: Query<(&Piece, &mut Visibility), Without<Body>>) {
    for (p, mut v) in &mut still {
        if p.0 == "traveller" {
            v.set_if_neq(if view.photo == 1.0 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_camera(
    time: Res<Time>,
    input: Res<PlayerInput>,
    seated: Res<Seated>,
    walk: Option<Res<Walk>>,
    ready: Res<WalkReady>,
    space: SpatialQuery,
    homes: Query<(&Home, &GlobalTransform)>,
    eyes: Query<&Transform, (With<Eyes>, Without<WalkCamera>)>,
    player: Query<&Transform, (With<Player>, Without<WalkCamera>, Without<Eyes>)>,
    mut body: Query<&mut Visibility, With<Body>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<WalkCamera>>,
    mut view: ResMut<View>,
    (driving, cars): (Res<Driving>, Query<(&Transform, &Vehicle), (Without<WalkCamera>, Without<Eyes>, Without<Player>)>),
) {
    let (Ok((mut t, mut proj)), Ok(eyes)) = (cam.single_mut(), eyes.single()) else { return };
    let dt = time.delta_secs();
    let rot = Quat::from_euler(EulerRot::YXZ, input.yaw, input.pitch, 0.0);
    let mut fov = 60f32;
    let car = driving.car.and_then(|c| cars.get(c).ok());
    if car.is_none() || !view.third || view.fly {
        view.chase = None;
    }
    if let Some((at, v)) = car.filter(|_| !view.fly) {
        if let Ok(mut b) = body.single_mut() {
            b.set_if_neq(Visibility::Hidden);
        }
        if view.third {
            // сзади: камера догоняет дом мягко, чужие стены и деревья её не закрывают
            let k = view.back / 3.4;
            let (mut goal, look) = chase_view(v, at, driving.look.x);
            goal = look + (goal - look) * k + Vec3::Y * driving.look.y * -6.0;
            let eye = match view.chase {
                Some(old) => old.lerp(goal, 1.0 - (-dt * 5.0).exp()),
                None => goal,
            };
            view.chase = Some(eye);
            let mut eye = eye;
            let dir = eye - look;
            if let Ok(d) = Dir3::new(dir)
                && let Some(hit) = space.cast_shape(&Collider::sphere(0.3), look, Quat::IDENTITY, d, &ShapeCastConfig { max_distance: dir.length(), ignore_origin_penetration: true, ..default() }, &SpatialQueryFilter::from_mask([Layer::World]))
            {
                eye = look + dir.normalize() * hit.distance.max(2.0);
            }
            *t = Transform::from_translation(eye).looking_at(look, Vec3::Y);
        } else {
            *t = cab_view(v, at, driving.look - Vec2::Y * 0.12);
        }
    } else if view.fly {
        *t = Transform::from_translation(view.at).with_rotation(rot);
        if let Ok(mut v) = body.single_mut() {
            *v = Visibility::Inherited;
        }
    } else {
        // в доме тесно: там всегда глазами
        let inside = seated.0.is_some() || homes.iter().any(|(h, gt)| in_home(h, gt, eyes.translation));
        let goal = if view.third && !inside { view.back } else { 0.0 };
        let mut free = goal;
        let head = player.single().map(|p| p.translation + Vec3::Y * (EYE + 0.05)).unwrap_or(eyes.translation);
        let side = rot * Vec3::X * 0.38;
        if goal > 0.0 {
            let filter = SpatialQueryFilter::from_mask([Layer::World, Layer::House]);
            let dir = side + rot * Vec3::Z * goal + Vec3::Y * 0.12;
            if let Ok(d) = Dir3::new(dir) {
                let c = ShapeCastConfig { max_distance: dir.length(), ignore_origin_penetration: true, ..default() };
                if let Some(hit) = space.cast_shape(&Collider::sphere(0.18), head, Quat::IDENTITY, d, &c, &filter) {
                    free = goal * (hit.distance / dir.length()).clamp(0.0, 1.0);
                }
            }
        }
        // к стене камера прижимается сразу, отходит плавно
        view.now = if free < view.now { free } else { view.now + (free - view.now) * (1.0 - (-dt * 5.0).exp()) };
        let k = (view.now / view.back).clamp(0.0, 1.0);
        let eye = eyes.translation.lerp(head, k.min(0.2) * 5.0);
        t.translation = eye + side * k + rot * Vec3::Z * view.now + Vec3::Y * 0.12 * k;
        t.rotation = if seated.0.is_some() { eyes.rotation } else { rot };
        if let Ok(mut v) = body.single_mut() {
            v.set_if_neq(if view.now < 0.7 || view.photo == 1.0 { Visibility::Hidden } else { Visibility::Inherited });
        }
        // кадр заставки и мягкий уход из него
        if let Some(w) = &walk
            && view.photo > 0.0
        {
            if view.leaving && ready.0 {
                view.photo = (view.photo - dt / 1.8).max(0.0);
            }
            let k = view.photo * view.photo * (3.0 - 2.0 * view.photo);
            let (at, yaw, pitch, f) = w.0.photo;
            let r = Quat::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0);
            t.translation = t.translation.lerp(at, k);
            t.rotation = t.rotation.slerp(r, k);
            fov = fov + (f - fov) * k;
        }
    }
    if let Projection::Perspective(p) = proj.as_mut()
        && (p.fov - fov.to_radians()).abs() > 1e-4
    {
        p.fov = fov.to_radians();
    }
}

/// Внутри ли точка коробки салона: по полу и крыше из столкновений дома.
fn in_home(h: &Home, gt: &GlobalTransform, p: Vec3) -> bool {
    let q = gt.affine().inverse().transform_point3(p);
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (c, s) in &h.0.colliders {
        let (c, s) = (home_walk::home::v(*c), home_walk::home::v(*s));
        lo = lo.min(c - s / 2.0);
        hi = hi.max(c + s / 2.0);
    }
    q.x > lo.x && q.x < hi.x && q.z.abs() < 1.3 && q.y > 1.5 && q.y < hi.y
}
