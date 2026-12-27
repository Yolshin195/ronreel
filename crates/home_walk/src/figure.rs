//! Видимое тело персонажа: модель из жёстких частей на узлах `hips, spine,
//! head, arm_*, fore_*, leg_*, shin_*`, которую крутит код. Одинаково для
//! всех: позу дают скорость, взгляд и место из [`Walker`], и ей всё равно,
//! кто персонажем управляет.
//!
//! У модели с фонарём (узел `light`, материал `lamp`) свет разгорается, когда
//! персонаж говорит.

use avian3d::prelude::LinearVelocity;
use bevy::camera::visibility::RenderLayers;
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::{WorldAssetRoot, WorldInstanceReady};
use std::f32::consts::{PI, TAU};

use crate::data::SeatKind;
use crate::player::*;

/// Слой, который видят все камеры, кроме глаз самого персонажа: от первого
/// лица своё тело не заслоняет вид, а другим его видно.
pub const OWN_BODY: usize = 1;

/// Модель персонажа, путь внутри assets. Ставится рядом с [`Walker`].
#[derive(Component, Clone, Debug)]
pub struct Figure(pub String);

/// Что персонаж делает поверх ходьбы.
#[derive(Component, Clone, Debug, Default)]
pub struct Acting {
    /// Сколько секунд ещё машет рукой.
    pub wave: f32,
    /// Громкость речи сейчас, 0..1.
    pub voice: f32,
    /// Держит телефон в правой руке, 0..1; `selfie` — на вытянутой, к себе.
    pub phone: f32,
    pub selfie: bool,
    /// Смотрит вдаль, ладонь козырьком.
    pub shade: bool,
    /// Жест из сценария: суставы и насколько он вошёл в силу, 0..1.
    pub gesture: Vec<(Joint, Quat)>,
    pub gesture_k: f32,
}

/// Сустав, который ведёт жест. `ArmL` — сторона узла `arm_l`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Spine = 1,
    Head = 2,
    ArmL = 3,
    ArmR = 4,
    ForeL = 5,
    ForeR = 6,
}

/// Смотрит из собственных глаз: тело прячется от своей камеры.
#[derive(Component)]
pub struct FirstPerson;

/// Модель тела в мире.
#[derive(Component)]
pub struct FigureModel;

const JOINTS: [&str; 10] = ["hips", "spine", "head", "arm_l", "arm_r", "fore_l", "fore_r", "leg_l", "leg_r", "shin_l"];
const COUNT: usize = JOINTS.len() + 1;

#[derive(Component)]
struct Body {
    owner: Entity,
    /// `JOINTS` и `shin_r`.
    joints: [Option<Entity>; COUNT],
    size: Size,
    phase: f32,
    speed: f32,
    yaw: f32,
    settled: bool,
    voice: f32,
    /// Разговаривает ли, 0..1: в отличие от `voice`, не гаснет между словами.
    talk: f32,
    t: f32,
}

/// Размеры модели, м: посадка и шаг одни и те же на любом росте.
#[derive(Clone, Copy, Debug)]
struct Size {
    hips: f32,
    thigh: f32,
    shin: f32,
    /// Глаза над бёдрами.
    eye: f32,
}

impl Default for Size {
    fn default() -> Self {
        Self { hips: 0.6, thigh: 0.29, shin: 0.29, eye: 0.8 }
    }
}

/// Свет фонаря-головы.
#[derive(Component)]
struct Lamp {
    owner: Entity,
    material: Handle<StandardMaterial>,
}

pub struct FigurePlugin;

impl Plugin for FigurePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (dress, own_eyes))
            .add_systems(PostUpdate, (pose, glow).chain().before(TransformSystems::Propagate))
            .add_observer(find_joints);
    }
}

fn dress(mut commands: Commands, server: Res<AssetServer>, new: Query<(Entity, &Figure, &Walker), Added<Figure>>) {
    for (e, f, w) in &new {
        let body = Body { owner: e, joints: [None; COUNT], size: Size::default(), phase: 0.0, speed: 0.0, yaw: w.yaw, settled: false, voice: 0.0, talk: 0.0, t: 0.0 };
        let root = commands.spawn((Name::new("тело"), body, Transform::from_xyz(0.0, -FLOAT, 0.0), Visibility::default(), ChildOf(e))).id();
        // модель смотрит на +Z, а персонажи — на −Z
        commands.spawn((
            FigureModel,
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(f.0.clone()))),
            Transform::from_rotation(Quat::from_rotation_y(PI)),
            Visibility::default(),
            ChildOf(root),
        ));
        commands.entity(e).insert_if_new((Acting::default(), Visibility::default()));
    }
}

#[allow(clippy::too_many_arguments)]
fn find_joints(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    models: Query<&ChildOf, With<FigureModel>>,
    mut bodies: Query<&mut Body>,
    children: Query<&Children>,
    names: Query<(&Name, &Transform)>,
    lamps: Query<&GltfMaterialName>,
    parents: Query<&ChildOf>,
    skins: Query<(), With<bevy::mesh::skinning::SkinnedMesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(root) = models.get(ready.entity) else { return };
    let Ok(mut body) = bodies.get_mut(root.parent()) else { return };
    let mut material = None;
    let mut bulb = None;
    for e in children.iter_descendants(ready.entity) {
        if lamps.get(e).is_ok_and(|m| m.0 == "lamp") {
            let m = material.get_or_insert_with(|| mats.add(StandardMaterial { unlit: true, base_color: Color::linear_rgb(1.6, 1.6, 1.6), ..default() }));
            commands.entity(e).insert((MeshMaterial3d(m.clone()), bevy::light::NotShadowCaster));
        }
        if skins.contains(e) {
            // границы посчитаны для стойки, а сидя и лёжа тело не там
            commands.entity(e).insert(bevy::camera::visibility::NoFrustumCulling);
        }
        let Ok((name, t)) = names.get(e) else { continue };
        let k = JOINTS.iter().position(|j| *j == name.as_str()).or((name.as_str() == "shin_r").then_some(COUNT - 1));
        if let Some(k) = k {
            body.joints[k] = Some(e);
            let y = t.translation.y;
            match name.as_str() {
                "hips" => body.size.hips = y,
                "shin_l" => body.size.shin = -y,
                _ => {}
            }
        }
        if name.as_str() == "point_light" {
            bulb = Some(e);
        }
    }
    // до колена и до пола: сколько осталось от бёдер
    let thigh = body.size.shin;
    body.size.thigh = thigh;
    body.size.shin = (body.size.hips - 0.02 - thigh).max(0.1);
    // глаза: складываем смещения узлов от головы к бёдрам
    let mut at = children.iter_descendants(ready.entity).find(|e| names.get(*e).is_ok_and(|n| n.0.as_str() == "point_eye"));
    let mut eye = 0.0;
    while let Some(e) = at {
        let Ok((name, t)) = names.get(e) else { break };
        if name.as_str() == "hips" {
            body.size.eye = eye;
            break;
        }
        eye += t.translation.y;
        at = parents.get(e).ok().map(|p| p.parent());
    }
    if let (Some(material), Some(bulb)) = (material, bulb) {
        commands.entity(bulb).insert((
            Lamp { owner: body.owner, material },
            PointLight { color: Color::linear_rgb(1.0, 0.68, 0.34), intensity: 2500.0, range: 7.0, radius: 0.09, shadow_maps_enabled: false, ..default() },
        ));
    }
}

/// Углы суставов позы: вперёд — минус вокруг X (модель смотрит на +Z).
#[derive(Clone, Copy, Debug)]
struct Pose {
    joints: [Quat; COUNT],
}

fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}

/// Колени и бёдра сидящего: ступни достают до пола, если бёдра на высоте `h`.
fn seat_angles(h: f32, s: &Size) -> (f32, f32) {
    let a = ((h - 0.02 - s.shin) / s.thigh).clamp(-0.35, 1.0).acos();
    (-a, a)
}

#[allow(clippy::too_many_arguments)]
fn stance(phase: f32, k: f32, seat: Option<(SeatKind, f32)>, size: &Size, look: (f32, f32), act: &Acting, (voice, talk): (f32, f32), t: f32) -> Pose {
    let wave = act.wave;
    let mut j = [Quat::IDENTITY; COUNT];
    let s = phase.sin() * k;
    let breath = (t * 1.7).sin() * 0.012;
    match seat {
        None => {
            j[7] = rx(-s * 0.62);
            j[8] = rx(s * 0.62);
            // колено сгибается у той ноги, что идёт вперёд
            j[9] = rx((phase.cos() * k).max(0.0) * 0.75);
            j[COUNT - 1] = rx((-phase.cos() * k).max(0.0) * 0.75);
            j[3] = rx(s * 0.5 + breath);
            j[4] = rx(-s * 0.5 + breath);
            j[5] = rx(-0.12 - 0.22 * k);
            j[6] = rx(-0.12 - 0.22 * k);
            j[1] = rx(0.07 * k + breath);
        }
        Some((SeatKind::Lie, _)) => {
            j[3] = Quat::from_rotation_z(-0.12);
            j[4] = Quat::from_rotation_z(0.12);
        }
        Some((kind, h)) => {
            let (thigh, knee) = seat_angles(h, size);
            for l in [7, 8] {
                j[l] = rx(thigh);
            }
            j[9] = rx(knee);
            j[COUNT - 1] = rx(knee);
            let (arm, fore) = if kind == SeatKind::Drive { (-0.95, -0.55) } else { (-0.42, -0.95) };
            for a in [3, 4] {
                j[a] = rx(arm + breath);
                j[a + 2] = rx(fore);
            }
            j[1] = rx(breath);
        }
    }
    let lying = matches!(seat, Some((SeatKind::Lie, _)));
    // речь: руки по очереди помогают словам, корпус подаётся вперёд
    if talk > 0.0 && !lying {
        let beat = (t * 5.3).sin();
        // раз в несколько секунд ведущая рука меняется, иногда работают обе
        let turn = (t * 0.9).sin();
        let drives = matches!(seat, Some((SeatKind::Drive, _)));
        for (arm, side, lead) in [(4, 1.0, 0.6 + turn), (3, -1.0, 0.6 - turn)] {
            // за рулём одна рука всегда на руле
            let k = if drives && arm == 3 { 0.0 } else { talk * lead.clamp(0.0, 1.0) };
            let open = 0.16 + 0.1 * (t * 1.9 + side).sin();
            j[arm] = j[arm].slerp(Quat::from_rotation_z(side * open) * rx(-0.62 + 0.14 * beat), k);
            j[arm + 2] = j[arm + 2].slerp(rx(-1.35 + (0.2 + 0.25 * voice) * (t * 7.1 + side).sin()), k);
        }
        if !drives {
            j[1] = rx(talk * (0.06 + 0.03 * (t * 1.3).sin())) * Quat::from_rotation_z(talk * 0.035 * (t * 1.1).sin()) * j[1];
        }
    }
    if act.phone > 0.0 {
        let (arm, fore) = if act.selfie { (-1.5, -0.15) } else { (-1.05, -0.75) };
        // `arm_l` названа от зрителя: это правая рука самого персонажа
        j[3] = j[3].slerp(rx(arm), act.phone);
        j[5] = j[5].slerp(rx(fore), act.phone);
    }
    if act.shade {
        j[3] = Quat::from_rotation_z(-1.2) * rx(-0.25);
        j[5] = Quat::from_rotation_z(-2.35) * rx(-0.2);
    }
    if wave > 0.0 {
        let k = (wave / 0.3).min(1.0);
        j[3] = j[3].slerp(Quat::from_rotation_z(-2.35), k);
        j[5] = j[5].slerp(Quat::from_rotation_z(-0.35 + 0.5 * (t * 9.0).sin()), k);
    }
    for (joint, q) in act.gesture.iter().filter(|g| g.0 != Joint::Head) {
        j[*joint as usize] = j[*joint as usize].slerp(*q, act.gesture_k);
    }
    if !lying {
        let (yaw, pitch) = look;
        j[1] = Quat::from_rotation_y(yaw * 0.3) * j[1];
        j[2] = Quat::from_rotation_y(yaw * 0.7) * rx(-pitch * 0.7 + voice * 0.12 * (t * 6.0).sin())
            * Quat::from_rotation_y(talk * 0.1 * (t * 1.5).sin())
            * Quat::from_rotation_z(talk * 0.07 * (t * 2.1).sin());
        if let Some((_, q)) = act.gesture.iter().find(|g| g.0 == Joint::Head) {
            j[2] *= Quat::IDENTITY.slerp(*q, act.gesture_k);
        }
    }
    Pose { joints: j }
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Лежит: лицом вверх, ноги к середине кровати (она на оси дома).
fn lying(eye_z: f32, home: Quat) -> Quat {
    let feet = home * Vec3::new(0.0, 0.0, if eye_z > 0.0 { -1.0 } else { 1.0 });
    let up = -feet;
    Quat::from_mat3(&Mat3::from_cols(up.cross(Vec3::Y), up, Vec3::Y))
}

/// Скорость пола под персонажем: он стоит в едущем доме.
#[derive(Component, Default, Debug, Clone, Copy)]
pub struct OnFloor(pub Vec3);

fn pose(
    time: Res<Time>,
    mut walkers: Query<(&Walker, &LinearVelocity, &mut Acting, Option<&OnFloor>)>,
    homes: Query<&GlobalTransform, Without<Walker>>,
    mut bodies: Query<(&mut Body, &mut Transform)>,
    mut joints: Query<&mut Transform, Without<Body>>,
) {
    let dt = time.delta_secs().min(0.1);
    let k = |r: f32| 1.0 - (-dt * r).exp();
    for (mut b, mut root) in &mut bodies {
        let Ok((w, v, mut act, floor)) = walkers.get_mut(b.owner) else { continue };
        b.t += dt;
        act.wave = (act.wave - dt).max(0.0);
        b.voice += (act.voice - b.voice) * k(14.0);
        let (talk, rate) = if act.voice > 0.05 { (1.0, 5.0) } else { (0.0, 1.6) };
        b.talk += (talk - b.talk) * k(rate);
        let v = v.0 - floor.map_or(Vec3::ZERO, |f| f.0);
        let flat = if w.seat.is_some() { Vec2::ZERO } else { Vec2::new(v.x, v.z) };
        let speed = flat.length();
        b.speed += (speed - b.speed) * k(10.0);
        b.phase = (b.phase + b.speed * dt * 3.4) % TAU;
        let seat = w.seat.as_ref().map(|(s, home)| (s, homes.get(*home).map(|h| h.rotation()).unwrap_or_default()));

        // куда повёрнуто тело: по ходу, в кресле — как кресло, стоя — за взглядом
        let first = !b.settled;
        b.settled = true;
        let goal = match &seat {
            Some((s, home)) => s.yaw.to_radians() + home.to_euler(EulerRot::YXZ).0,
            // снимает — идёт боком или назад, но телефон смотрит туда же, куда он сам
            None if act.phone > 0.1 => w.yaw,
            None if speed > 0.35 => (-flat.x).atan2(-flat.y),
            None => {
                let d = wrap(w.yaw - b.yaw);
                if d.abs() > 0.85 { w.yaw - d.signum() * 0.35 } else { b.yaw }
            }
        };
        b.yaw = if first { w.yaw } else { b.yaw + wrap(goal - b.yaw) * k(if seat.is_some() { 14.0 } else { 9.0 }) };
        let look = (wrap(w.yaw - b.yaw).clamp(-1.25, 1.25), w.pitch.clamp(-0.9, 0.9));

        // где стоит корень (точка между ступнями) относительно середины капсулы
        let stride = (b.speed / 2.6).clamp(0.0, 1.3);
        let (at, rot, kind) = match &seat {
            None => (Vec3::Y * (-FLOAT + (b.phase.cos().abs() - 0.6) * 0.03 * stride), Quat::from_rotation_y(b.yaw), None),
            Some((s, home)) if s.kind == SeatKind::Lie => {
                let r = lying(s.eye.2, *home);
                // глаза на подушке: корень ниже по телу, спина у матраса
                (Vec3::Y * (EYE - 0.17) + r * Vec3::NEG_Y * (b.size.hips + b.size.eye), r * Quat::from_rotation_y(PI), Some((s.kind, 0.0)))
            }
            Some((s, _)) => {
                let h = (s.eye.1 - s.at.1 - b.size.eye).max(b.size.shin * 0.8);
                let floor = s.at.1 - s.eye.1 + EYE;
                let r = Quat::from_rotation_y(b.yaw);
                (Vec3::Y * (floor + h - b.size.hips) + r * Vec3::Z * 0.14, r, Some((s.kind, h)))
            }
        };
        if first {
            root.translation = at;
            root.rotation = rot;
        } else {
            let q = k(if seat.is_some() { 7.0 } else { 16.0 });
            root.translation = root.translation.lerp(at, q);
            root.rotation = if kind.is_none() { rot } else { root.rotation.slerp(rot, q) };
        }
        let p = stance(b.phase, stride, kind, &b.size, look, &act, (b.voice, b.talk), b.t);
        let quick = if kind.is_none() && stride > 0.05 { k(24.0) } else { k(9.0) };
        for (e, goal) in b.joints.iter().zip(p.joints) {
            if let Some(mut t) = e.and_then(|e| joints.get_mut(e).ok()) {
                t.rotation = t.rotation.slerp(goal, quick);
            }
        }
    }
}

/// Фонарь: ровный тёплый свет, а на словах ярче.
fn glow(bodies: Query<&Body>, mut lamps: Query<(&Lamp, &mut PointLight)>, mut mats: ResMut<Assets<StandardMaterial>>, mut last: Local<f32>) {
    for (l, mut p) in &mut lamps {
        let Some(b) = bodies.iter().find(|b| b.owner == l.owner) else { continue };
        let v = b.voice * (0.85 + 0.15 * (b.t * 11.0).sin());
        p.intensity = 2500.0 + 14000.0 * v;
        if (v - *last).abs() > 0.01 {
            *last = v;
            if let Some(mut m) = mats.get_mut(&l.material) {
                let k = 1.6 + 5.0 * v;
                m.base_color = Color::linear_rgb(k, k, k);
            }
        }
    }
}

/// Своё тело убирается из собственного вида, но остаётся видно остальным.
fn own_eyes(
    mut commands: Commands,
    bodies: Query<(Entity, &Body)>,
    first: Query<(), With<FirstPerson>>,
    children: Query<&Children>,
    meshes: Query<Option<&RenderLayers>, With<Mesh3d>>,
) {
    for (root, b) in &bodies {
        let want = if first.contains(b.owner) { RenderLayers::layer(OWN_BODY) } else { RenderLayers::default() };
        for e in children.iter_descendants(root) {
            if let Ok(now) = meshes.get(e)
                && now.cloned().unwrap_or_default() != want
            {
                commands.entity(e).insert(want.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feet_reach_the_floor_when_seated() {
        for s in [Size::default(), Size { hips: 0.8, thigh: 0.375, shin: 0.405, eye: 0.68 }] {
            for h in [s.shin * 0.9, s.shin + 0.1, s.shin + 0.2] {
                let (thigh, knee) = seat_angles(h, &s);
                let foot = h - 0.02 - s.thigh * thigh.cos() - s.shin * (thigh + knee).cos();
                assert!(foot.abs() < 0.06, "бёдра на {h}: ступня на {foot}");
            }
        }
    }

    #[test]
    fn lying_is_face_up_with_feet_to_the_middle() {
        let r = lying(0.6, Quat::IDENTITY);
        assert!((r * Vec3::Z - Vec3::Y).length() < 1e-4);
        assert!((r * Vec3::NEG_Y - Vec3::NEG_Z).length() < 1e-4);
    }

    #[test]
    fn head_turns_to_the_look() {
        let p = stance(0.0, 0.0, None, &Size::default(), (0.5, 0.0), &Acting::default(), (0.0, 0.0), 0.0);
        let f = p.joints[1] * p.joints[2] * Vec3::Z;
        assert!((f.x.atan2(f.z) - 0.5).abs() < 0.02);
    }
}
