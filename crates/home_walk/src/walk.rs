//! Прогулка от первого лица: взгляд, ходьба, «E» у двери, кровати и руля,
//! вещи в руках. Клавиши, мышь и пальцы пишут в [`PlayerInput`].

use avian3d::prelude::*;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::data::{SeatDef, SeatKind};
use crate::home::*;
use crate::physics::{Door, Layer};
use crate::player::*;

/// Камера в глазах героя.
#[derive(Component)]
pub struct Eyes;

/// Где сидит герой: место и дом, к которому оно привязано.
#[derive(Resource, Default)]
pub struct Seated(pub Option<(SeatDef, Entity)>);

/// Что под рукой: место, дверь или вещь.
#[derive(Resource, Default, Clone, Debug)]
pub struct Focus {
    pub entity: Option<Entity>,
    pub label: String,
}

/// Нажато «действие» (E, кнопка на экране, тест).
#[derive(Message)]
pub struct Act;

#[derive(Resource, Default)]
pub struct Held(pub Option<Entity>);

#[derive(Resource, Default)]
struct Fingers {
    walk: Option<(u64, Vec2)>,
    look: Option<u64>,
}

pub struct WalkPlugin;

impl Plugin for WalkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Seated>()
            .init_resource::<Focus>()
            .init_resource::<Held>()
            .init_resource::<Fingers>()
            .add_message::<Act>()
            .add_message::<Pressed>()
            .add_systems(
                Update,
                (spawn_hero, read_keys, read_touches, find_focus, act, carry, turn_wheel, move_eyes).chain(),
            )
            .add_systems(PostUpdate, (share_seat, hold_seated).chain().before(TransformSystems::Propagate));
    }
}

fn spawn_hero(
    mut commands: Commands,
    camp: Option<Res<Spawned>>,
    mut configs: ResMut<Assets<MovesConfig>>,
    mut input: ResMut<PlayerInput>,
    players: Query<(), With<Player>>,
) {
    let Some(camp) = camp else { return };
    if players.is_empty() {
        let e = spawn_player(&mut commands, &mut configs, v(camp.0.spawn));
        commands.entity(e).insert(TransformInterpolation);
        input.yaw = camp.0.spawn_yaw.to_radians();
    }
}

fn read_keys(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut input: ResMut<PlayerInput>,
    mut acts: MessageWriter<Act>,
) {
    let on = |a: &[KeyCode]| a.iter().any(|k| keys.pressed(*k)) as i32 as f32;
    use KeyCode::*;
    input.walk = Vec2::new(on(&[KeyD, ArrowRight]) - on(&[KeyA, ArrowLeft]), on(&[KeyW, ArrowUp]) - on(&[KeyS, ArrowDown]));
    input.run = keys.pressed(ShiftLeft);
    input.jump = keys.pressed(Space);
    if keys.just_pressed(KeyE) || keys.just_pressed(Enter) {
        acts.write(Act);
    }
    let Ok(mut c) = cursor.single_mut() else { return };
    if buttons.just_pressed(MouseButton::Left) {
        c.grab_mode = CursorGrabMode::Locked;
        c.visible = false;
    }
    if keys.just_pressed(Escape) {
        c.grab_mode = CursorGrabMode::None;
        c.visible = true;
    }
    if c.grab_mode != CursorGrabMode::None || buttons.pressed(MouseButton::Left) {
        look(&mut input, motion.delta * 0.0022);
    }
}

fn look(input: &mut PlayerInput, d: Vec2) {
    input.yaw -= d.x;
    input.pitch = (input.pitch - d.y).clamp(-1.45, 1.45);
}

/// Левая половина экрана — ходьба, правая — взгляд.
fn read_touches(touches: Res<Touches>, windows: Query<&Window>, mut f: ResMut<Fingers>, mut input: ResMut<PlayerInput>) {
    let Ok(w) = windows.single() else { return };
    for t in touches.iter_just_pressed() {
        if t.position().x < w.width() * 0.42 {
            f.walk = Some((t.id(), t.position()));
        } else {
            f.look = Some(t.id());
        }
    }
    if let Some((id, start)) = f.walk {
        match touches.get_pressed(id) {
            Some(t) => {
                let d = (t.position() - start) / 55.0;
                input.walk = Vec2::new(d.x, -d.y).clamp_length_max(1.0);
                input.run = d.length() > 1.7;
            }
            None => f.walk = None,
        }
    }
    if let Some(id) = f.look {
        match touches.get_pressed(id) {
            Some(t) => look(&mut input, t.delta() * 0.0055),
            None => f.look = None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn find_focus(
    seated: Res<Seated>,
    held: Res<Held>,
    eyes: Query<&GlobalTransform, With<Eyes>>,
    spots: Query<(Entity, &GlobalTransform, &Spot, &Reach)>,
    doors: Query<&Door>,
    toggles: Query<&Toggle>,
    names: Query<&Name>,
    loose: Query<&LooseItem>,
    others: Query<&Walker, Without<Player>>,
    parents: Query<&ChildOf>,
    space: SpatialQuery,
    mut focus: ResMut<Focus>,
) {
    let mut set = |entity, label: &str| {
        if focus.entity != entity || focus.label != label {
            *focus = Focus { entity, label: label.into() };
        }
    };
    if seated.0.is_some() {
        return set(None, "Встать");
    }
    if held.0.is_some() {
        return set(held.0, "Отпустить");
    }
    let Ok(eye) = eyes.single() else { return };
    let (p, fwd) = (eye.translation(), eye.forward());
    // вещь прямо перед глазами
    if let Some(hit) = space.cast_ray(p, fwd, 1.9, true, &SpatialQueryFilter::from_mask([Layer::Loose, Layer::House, Layer::Door]))
        && loose.contains(hit.entity)
    {
        let _ = names.get(hit.entity);
        return set(Some(hit.entity), "Взять");
    }
    let feet = p - Vec3::Y * (FLOAT + EYE);
    let mut best: Option<(f32, Entity, String)> = None;
    for (e, gt, spot, reach) in &spots {
        let at = gt.translation();
        let flat = (at - p).with_y(0.0);
        if flat.length() > reach.0 || (at.y - feet.y).abs() > 2.6 || (matches!(spot, Spot::Seat(_)) && (at.y - feet.y).abs() > 0.7) {
            continue;
        }
        if let (Spot::Seat(s), Ok(p)) = (spot, parents.get(e))
            && others.iter().any(|w| w.sits_on(&s.key, p.parent()))
        {
            continue;
        }
        // то, на что смотрим, важнее того, что ближе
        let aim = match spot {
            Spot::Seat(s) => gt.affine().transform_point3(v(s.eye) - v(s.at)),
            _ => at,
        };
        let facing = (aim - p).normalize_or_zero().dot(*fwd);
        let score = (1.0 - facing) * 1.6 + flat.length() * 0.5;
        if facing > 0.25 && best.as_ref().is_none_or(|b| score < b.0) {
            let label = match spot {
                Spot::Seat(s) => s.label.clone(),
                Spot::Door(d) => match doors.get(*d) {
                    Ok(d) if d.open => "Закрыть дверь".into(),
                    _ => "Открыть дверь".into(),
                },
                Spot::Toggle(t) => toggles
                    .get(*t)
                    .map(|t| if t.open { t.def.label_close.clone() } else { t.def.label_open.clone() })
                    .unwrap_or_default(),
                Spot::Button(label) if label.is_empty() => continue,
                Spot::Button(label) => label.clone(),
            };
            best = Some((score, e, label));
        }
    }
    match best {
        Some((_, e, l)) => set(Some(e), &l),
        None => set(None, ""),
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    (mut acts, mut pressed): (MessageReader<Act>, MessageWriter<Pressed>),
    mut commands: Commands,
    focus: Res<Focus>,
    mut seated: ResMut<Seated>,
    mut held: ResMut<Held>,
    mut input: ResMut<PlayerInput>,
    spots: Query<(&Spot, &ChildOf)>,
    homes: Query<&GlobalTransform>,
    mut doors: Query<&mut Door>,
    mut toggles: Query<&mut Toggle>,
    loose: Query<&LooseItem>,
    mut player: Query<(Entity, &mut Transform, &mut LinearVelocity), (With<Player>, Without<Led>)>,
) {
    if acts.read().count() == 0 {
        return;
    }
    let Ok((pe, mut ptf, mut vel)) = player.single_mut() else { return };
    if let Some((s, home)) = seated.0.take() {
        // встать: ноги в точку выхода
        if let Ok(h) = homes.get(home) {
            ptf.translation = h.transform_point(v(s.exit)) + Vec3::Y * FLOAT;
        }
        vel.0 = Vec3::ZERO;
        input.seated = false;
        input.pitch = 0.0;
        commands.entity(pe).remove::<RigidBodyDisabled>();
        return;
    }
    if held.0.take().is_some() {
        return;
    }
    let Some(e) = focus.entity else { return };
    if loose.contains(e) {
        held.0 = Some(e);
        return;
    }
    let Ok((spot, home)) = spots.get(e) else { return };
    match spot {
        Spot::Door(d) => {
            if let Ok(mut d) = doors.get_mut(*d) {
                d.open = !d.open;
            }
        }
        Spot::Toggle(t) => {
            if let Ok(mut t) = toggles.get_mut(*t) {
                t.open = !t.open;
            }
        }
        Spot::Button(_) => {
            pressed.write(Pressed(e));
        }
        Spot::Seat(s) => {
            let yaw = homes.get(home.parent()).map(|h| h.rotation().to_euler(EulerRot::YXZ).0).unwrap_or(0.0);
            input.seated = true;
            input.yaw = s.yaw.to_radians() + yaw;
            input.pitch = s.pitch.to_radians();
            commands.entity(pe).insert(RigidBodyDisabled);
            seated.0 = Some((s.clone(), home.parent()));
        }
    }
}

/// Место героя видно и остальным: занятое второй раз не предложат.
/// Пока героя ведёт сценарий, наоборот: место выбирает он.
fn share_seat(mut seated: ResMut<Seated>, mut input: ResMut<PlayerInput>, mut player: Query<(&mut Walker, Has<Led>), With<Player>>) {
    let Ok((mut w, led)) = player.single_mut() else { return };
    if led {
        if w.seat.as_ref().map(|s| (&s.0.key, s.1)) != seated.0.as_ref().map(|s| (&s.0.key, s.1)) {
            seated.0 = w.seat.clone();
        }
        input.seated = w.seat.is_some();
        return;
    }
    if w.seat.as_ref().map(|s| (&s.0.key, s.1)) != seated.0.as_ref().map(|s| (&s.0.key, s.1)) {
        w.seat = seated.0.clone();
    }
}

/// Кто сидит, едет вместе с домом. Место берём этого же кадра: по прошлому
/// сидящий отставал бы от едущего дома.
pub fn hold_seated(homes: Query<&Transform, Without<Walker>>, mut walkers: Query<(&Walker, &mut Transform)>) {
    for (w, mut p) in &mut walkers {
        if let Some((s, home)) = &w.seat
            && let Ok(h) = homes.get(*home)
        {
            p.translation = h.transform_point(v(s.eye)) - Vec3::Y * EYE;
        }
    }
}

/// Вещь в руках тянется к точке перед глазами. Отпустил — падает и летит.
fn carry(
    time: Res<Time>,
    mut held: ResMut<Held>,
    eyes: Query<&GlobalTransform, With<Eyes>>,
    mut items: Query<(&Transform, &mut LinearVelocity, &mut AngularVelocity)>,
) {
    let (Some(e), Ok(eye)) = (held.0, eyes.single()) else { return };
    let Ok((tf, mut vel, mut ang)) = items.get_mut(e) else { return };
    let goal = eye.translation() + eye.forward() * 0.95 - Vec3::Y * 0.12;
    let d = goal - tf.translation;
    if d.length() > 2.6 {
        held.0 = None;
        return;
    }
    vel.0 = (d * 11.0).clamp_length_max(7.0);
    ang.0 *= (-time.delta_secs() * 8.0).exp();
}

/// За рулём A и D крутят руль, он сам возвращается.
fn turn_wheel(
    time: Res<Time>,
    seated: Res<Seated>,
    input: Res<PlayerInput>,
    mut wheels: Query<(&mut SteeringWheel, &mut Transform, &GlobalTransform)>,
    homes: Query<&GlobalTransform, With<Home>>,
) {
    let driving = seated.0.as_ref().filter(|s| s.0.kind == SeatKind::Drive).and_then(|s| homes.get(s.1).ok());
    for (mut w, mut tf, gt) in &mut wheels {
        let mine = driving.is_some_and(|h| h.translation().distance(gt.translation()) < 6.0);
        let goal = if mine { -input.walk.x * 2.4 } else { 0.0 };
        w.angle += (goal - w.angle) * (1.0 - (-time.delta_secs() * 3.5).exp());
        tf.rotation = w.rest * Quat::from_rotation_y(w.angle);
    }
}

/// Камера догоняет глаза героя: плавно на ступенях, мягко при посадке.
fn move_eyes(
    time: Res<Time>,
    input: Res<PlayerInput>,
    seated: Res<Seated>,
    homes: Query<&GlobalTransform, (Without<Player>, Without<Eyes>)>,
    player: Query<&Transform, (With<Player>, Without<Eyes>)>,
    mut eyes: Query<&mut Transform, With<Eyes>>,
    mut settle: Local<f32>,
) {
    let (Ok(p), Ok(mut e)) = (player.single(), eyes.single_mut()) else { return };
    let mut goal = p.translation + Vec3::Y * EYE;
    if let Some((s, home)) = &seated.0
        && let Ok(h) = homes.get(*home)
    {
        goal = h.transform_point(v(s.eye));
        *settle = 0.5;
    }
    let dt = time.delta_secs();
    let k = |r: f32| 1.0 - (-dt * r).exp();
    let far = e.translation.distance(goal) > 6.0;
    if far {
        e.translation = goal;
    } else if *settle > 0.0 {
        // садимся или встаём: камера переезжает
        *settle -= dt;
        e.translation = e.translation.lerp(goal, k(7.0));
    } else {
        e.translation.x = goal.x;
        e.translation.z = goal.z;
        e.translation.y += (goal.y - e.translation.y) * k(16.0);
    }
    let rot = Quat::from_euler(EulerRot::YXZ, input.yaw, input.pitch, 0.0);
    e.rotation = e.rotation.slerp(rot, if *settle > 0.0 { k(9.0) } else { 1.0 });
}
