//! Камера и тело героя. `V` — от третьего или от первого лица, в доме всегда
//! от первого; `F` — облёт без тела. Прогулка начинается с кадра заставки:
//! путник стоит на камне, пока не тронешь клавиши.

use avian3d::prelude::*;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use dusk_world::DuskAssets;
use home_walk::figure::{Figure, FirstPerson};
use home_walk::home::Home;
use home_walk::physics::Layer;
use home_walk::player::EYE;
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
    /// Без надписей на экране.
    pub quiet: bool,
    /// Камера за машиной: где стояла в прошлом кадре.
    pub chase: Option<Vec3>,
    /// Как далеко камера от героя.
    pub back: f32,
    /// Куда долетела свободная камера.
    pub at: Vec3,
    /// Куда смотрит камера в облёте, если не туда, куда герой.
    pub gaze: Option<(f32, f32)>,
    /// Угол этого взгляда со стороны, градусы.
    pub lens: Option<f32>,
    /// Окно не рисуем: ролик пишется в файл без зрителя.
    pub blind: bool,
    pub now: f32,
}

impl Default for View {
    fn default() -> Self {
        Self { photo: 1.0, leaving: false, third: true, fly: false, quiet: false, chase: None, back: 3.4, at: Vec3::ZERO, gaze: None, lens: None, blind: false, now: 0.0 }
    }
}

/// Модель героя.
pub const HERO: &str = "people/hero.glb";

/// Камера, которой рисуется прогулка.
#[derive(Component)]
pub struct WalkCamera;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .add_systems(Update, spawn_body)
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
    if input.walk != Vec2::ZERO || input.jump || mouse.just_pressed(MouseButton::Left) || keys.any_just_pressed([KeyCode::KeyE, KeyCode::KeyV, KeyCode::KeyF]) {
        view.leaving = true;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        view.quiet = !view.quiet;
    }
    if keys.just_pressed(KeyCode::Digit0) {
        (view.photo, view.leaving, view.fly) = (1.0, false, false);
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
            view.leaving = true;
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
    let up = keys.pressed(KeyCode::Space) as i32 - keys.pressed(KeyCode::KeyQ) as i32;
    let speed = if input.run { 60.0 } else { 14.0 };
    let d = rot * Vec3::new(input.walk.x, 0.0, -input.walk.y) + Vec3::Y * up as f32;
    if view.gaze.is_some() {
        return; // смотрим со стороны, герой живёт как жил
    }
    view.at += d * speed * time.delta_secs();
    input.walk = Vec2::ZERO;
    input.jump = false;
}

/// Телу героя — модель. Он такой же персонаж, как остальные.
fn spawn_body(mut commands: Commands, assets: Option<Res<DuskAssets>>, player: Query<Entity, (With<Player>, Without<Figure>)>) {
    if let (Some(_), Ok(player)) = (assets, player.single()) {
        commands.entity(player).insert(Figure(HERO.into()));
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
    mut commands: Commands,
    hero: Query<(Entity, Has<FirstPerson>), With<Player>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<WalkCamera>>,
    mut view: ResMut<View>,
    (driving, cars, tows): (Res<Driving>, Query<(&Transform, &Vehicle), (Without<WalkCamera>, Without<Eyes>, Without<Player>)>, Query<&home_drive::Towed>),
) {
    let (Ok((mut t, mut proj)), Ok(eyes)) = (cam.single_mut(), eyes.single()) else { return };
    let dt = time.delta_secs();
    let rot = Quat::from_euler(EulerRot::YXZ, input.yaw, input.pitch, 0.0);
    let mut fov = 60f32;
    let own;
    let car = driving.car.and_then(|c| cars.get(c).ok());
    if car.is_none() || !view.third || view.fly {
        view.chase = None;
    }
    if let Some((at, v)) = car.filter(|_| !view.fly) {
        own = !view.third;
        if view.third {
            // сзади: камера догоняет дом мягко, чужие стены и деревья её не закрывают
            // караван длиннее: камера дальше
            let long = tows.iter().any(|t| Some(t.by) == driving.car);
            let k = view.back / 3.4 * if long { 1.55 } else { 1.0 };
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
        let rot = view.gaze.map(|(y, p)| Quat::from_euler(EulerRot::YXZ, y, p, 0.0)).unwrap_or(rot);
        *t = Transform::from_translation(view.at).with_rotation(rot);
        fov = view.lens.filter(|_| view.gaze.is_some()).unwrap_or(fov);
        own = false;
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
        own = view.now < 0.7 && view.photo == 0.0;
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
    if let Ok((e, now)) = hero.single()
        && now != own
    {
        if own {
            commands.entity(e).insert(FirstPerson);
        } else {
            commands.entity(e).remove::<FirstPerson>();
        }
    }
    if let Projection::Perspective(p) = proj.as_mut()
        && (p.fov - fov.to_radians()).abs() > 1e-4
    {
        p.fov = fov.to_radians();
    }
}

/// Внутри ли точка коробки салона: по полу и крыше из столкновений дома.
pub fn in_home(h: &Home, gt: &GlobalTransform, p: Vec3) -> bool {
    let q = gt.affine().inverse().transform_point3(p);
    if !h.0.room.is_empty() {
        return h.0.room.iter().any(|(c, s)| (q - home_walk::home::v(*c)).abs().cmplt(home_walk::home::v(*s) / 2.0).all());
    }
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for (c, s) in &h.0.colliders {
        let (c, s) = (home_walk::home::v(*c), home_walk::home::v(*s));
        lo = lo.min(c - s / 2.0);
        hi = hi.max(c + s / 2.0);
    }
    q.x > lo.x && q.x < hi.x && q.z.abs() < 1.3 && q.y > 1.5 && q.y < hi.y
}
