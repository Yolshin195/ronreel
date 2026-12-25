//! Человечек со скелетом, который двигается по позам из `scene_core::rig`.
//! Если в библиотеке есть модель актёра (`assets/models/<model>.glb`) со
//! скелетом, кости которого названы как суставы (`spine`, `neck`,
//! `shoulder_l`, ...), двигается она. Иначе человечек строится кодом из
//! коробок на суставах.
//!
//! - стоит и дышит;
//! - во время своей реплики `Say` жестикулирует сам;
//! - `Gesture(name: ...)` в сценарии — заметный жест (машет, кивает, ...);
//! - при `MoveTo` идёт шагом.

use bevy::prelude::*;
use scene_core::rig::{self, GestureKind, HumanoidLook, Joint};
use scene_core::{Action, Object};
use std::collections::HashMap;

use crate::player::Player;
use crate::scene::Actor;

/// Сустав человечка.
#[derive(Component)]
pub struct RigJoint;

/// Как актёр стоит без движения: куда смотрит (радианы), сидит ли и где.
#[derive(Component, Clone, Default)]
pub struct Stance {
    pub yaw: f32,
    pub sit: bool,
    /// Место из `nav.seats`, на котором сидит.
    pub seat: Option<String>,
    /// Высота над полом (куб парит), у человечка 0.
    pub hover: f32,
}

/// Настроение актёра (действие `Mood`).
#[derive(Component, Clone, Copy, Default)]
pub struct ActorMood(pub scene_core::Mood);

/// Повернуть угол `from` к `to` на долю `k` по короткой дуге (радианы).
pub fn turn(from: f32, to: f32, k: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let d = (to - from + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    from + d * k
}

/// Актёр со скелетом: суставы и состояние шага.
#[derive(Component)]
pub struct Rigged {
    joints: HashMap<Joint, Entity>,
    /// Для костей модели: повороты покоя (у блочного человечка пусто).
    rest: HashMap<Joint, BoneRest>,
    last_pos: Option<Vec3>,
    walk_phase: f32,
    walk_weight: f32,
}

/// Поворот кости в покое и её родителя, в осях актёра. Поза из движка
/// задана в осях актёра, поэтому локальный поворот кости:
/// `родитель⁻¹ · поза · кость`.
struct BoneRest {
    parent: Quat,
    own: Quat,
}

/// Модель актёра со скелетом загружается; когда кости появятся в мире,
/// [`bind_skins`] привяжет к ним позы и части из `parts`.
#[derive(Component)]
pub struct PendingSkin {
    pub parts: Vec<Object>,
}

fn deg(e: rig::Euler) -> Quat {
    Quat::from_euler(EulerRot::XYZ, e.0.to_radians(), e.1.to_radians(), e.2.to_radians())
}

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    cache: HashMap<[u8; 3], Handle<StandardMaterial>>,
}

impl Builder<'_, '_, '_> {
    fn mat(&mut self, c: (f32, f32, f32)) -> Handle<StandardMaterial> {
        let key = [(c.0 * 255.0) as u8, (c.1 * 255.0) as u8, (c.2 * 255.0) as u8];
        if let Some(h) = self.cache.get(&key) {
            return h.clone();
        }
        let h = self.materials.add(StandardMaterial {
            base_color: Color::srgb(c.0, c.1, c.2),
            perceptual_roughness: 0.85,
            ..default()
        });
        self.cache.insert(key, h.clone());
        h
    }

    /// Пустой узел-сустав.
    fn joint(&mut self, parent: Entity, joint: Joint, at: Vec3) -> Entity {
        self.commands
            .spawn((RigJoint, Name::new(joint.name()), Transform::from_translation(at), Visibility::default(), ChildOf(parent)))
            .id()
    }

    /// Коробка (часть тела) с центром `at` относительно `parent`.
    fn block(&mut self, parent: Entity, size: Vec3, at: Vec3, color: (f32, f32, f32)) {
        let mesh = self.meshes.add(Cuboid::new(size.x, size.y, size.z));
        let mat = self.mat(color);
        self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at), ChildOf(parent)));
    }
}

/// Строит человечка под `root`. Части из `parts` с `attach` крепятся к
/// суставу, без `attach` — к корню актёра. Возвращает суставы.
pub fn spawn_humanoid(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    root: Entity,
    look: &HumanoidLook,
) -> HashMap<Joint, Entity> {
    let mut b = Builder { commands, meshes, materials, cache: HashMap::new() };
    let mut j = HashMap::new();
    let v = Vec3::new;

    // Таз — опора, от него ноги и позвоночник.
    let hips = b.commands.spawn((Transform::from_xyz(0.0, 0.9, 0.0), Visibility::default(), ChildOf(root))).id();
    b.block(hips, v(0.36, 0.16, 0.2), Vec3::ZERO, look.pants.rgb());

    for (side, x, hip_j, knee_j) in [(-1.0, -0.1, Joint::HipL, Joint::KneeL), (1.0, 0.1, Joint::HipR, Joint::KneeR)] {
        let _ = side;
        let hip = b.joint(hips, hip_j, v(x, -0.02, 0.0));
        b.block(hip, v(0.15, 0.42, 0.17), v(0.0, -0.21, 0.0), look.pants.rgb());
        let knee = b.joint(hip, knee_j, v(0.0, -0.43, 0.0));
        b.block(knee, v(0.14, 0.38, 0.16), v(0.0, -0.2, 0.0), look.pants.rgb());
        b.block(knee, v(0.16, 0.08, 0.26), v(0.0, -0.41, 0.04), look.shoes.rgb());
        j.insert(hip_j, hip);
        j.insert(knee_j, knee);
    }

    // Корпус.
    let spine = b.joint(hips, Joint::Spine, v(0.0, 0.08, 0.0));
    b.block(spine, v(0.42, 0.5, 0.22), v(0.0, 0.27, 0.0), look.shirt.rgb());
    j.insert(Joint::Spine, spine);

    // Голова: блок лица, волосы, глаза.
    let neck = b.joint(spine, Joint::Neck, v(0.0, 0.55, 0.0));
    b.block(neck, v(0.1, 0.06, 0.1), v(0.0, 0.03, 0.0), look.skin.rgb());
    b.block(neck, v(0.3, 0.3, 0.28), v(0.0, 0.2, 0.0), look.skin.rgb());
    b.block(neck, v(0.32, 0.08, 0.3), v(0.0, 0.37, 0.0), look.hair.rgb());
    b.block(neck, v(0.32, 0.16, 0.06), v(0.0, 0.29, -0.13), look.hair.rgb());
    for x in [-0.07, 0.07] {
        b.block(neck, v(0.05, 0.06, 0.02), v(x, 0.22, 0.14), (0.08, 0.08, 0.1));
    }
    j.insert(Joint::Neck, neck);

    // Руки: рукав, предплечье, кисть.
    for (x, sh_j, el_j) in [(-0.27, Joint::ShoulderL, Joint::ElbowL), (0.27, Joint::ShoulderR, Joint::ElbowR)] {
        let sh = b.joint(spine, sh_j, v(x, 0.48, 0.0));
        b.block(sh, v(0.13, 0.3, 0.14), v(0.0, -0.13, 0.0), look.shirt.rgb());
        let el = b.joint(sh, el_j, v(0.0, -0.3, 0.0));
        b.block(el, v(0.11, 0.26, 0.12), v(0.0, -0.13, 0.0), look.skin.rgb());
        b.block(el, v(0.12, 0.1, 0.12), v(0.0, -0.31, 0.0), look.skin.rgb());
        j.insert(sh_j, sh);
        j.insert(el_j, el);
    }
    j
}

/// Добавляет к актёру со скелетом компонент `Rigged`.
pub fn rigged(joints: HashMap<Joint, Entity>) -> Rigged {
    Rigged { joints, rest: HashMap::new(), last_pos: None, walk_phase: 0.0, walk_weight: 0.0 }
}

/// Куда крепить часть актёра: к суставу из `attach` или к корню.
pub fn attach_parent(joints: &HashMap<Joint, Entity>, root: Entity, part: &Object) -> Entity {
    part.attach
        .as_deref()
        .and_then(Joint::from_name)
        .and_then(|j| joints.get(&j).copied())
        .unwrap_or(root)
}

/// Каждый кадр: поза каждого человечка по тому, что он сейчас делает.
pub fn animate(
    player: Res<Player>,
    mut actors: Query<(&Actor, &mut Transform, &mut Rigged, Option<&Stance>, Option<&ActorMood>), Without<RigJoint>>,
    mut joints: Query<&mut Transform, With<RigJoint>>,
    speaking: Option<Res<crate::camcorder::Speaking>>,
    holding: Option<Res<crate::camcorder::Holding>>,
) {
    let t = player.time;
    let steps = player.timeline.steps();
    for (actor, mut tf, mut rig, stance, mood) in &mut actors {
        let stance = stance.cloned().unwrap_or_default();
        let mut pose = rig::idle(t);

        // Реплика: жестикулирует сам, плавно входя и выходя.
        let talking = player.timeline.active().find(|&i| {
            steps[i].actor == actor.0 && matches!(steps[i].action, Action::Say { .. })
        });
        if let Some(i) = talking {
            let s = &steps[i];
            let w = ((t - s.at) / 0.3).min((s.end() - t) / 0.3).clamp(0.0, 1.0);
            pose = pose.blend(&rig::talk(t, i as f32), w);
        } else if let Some(w) = speaking.as_ref().and_then(|s| s.0.get(&actor.0)).filter(|w| **w > 0.01) {
            // Говорит живой человек в микрофон: жесты по громкости голоса.
            pose = pose.blend(&rig::talk(t, 1.0), (w * 1.6).min(1.0));
        }

        // Шаг, пока актёр перемещается.
        let pos = tf.translation;
        let delta = rig.last_pos.map(|p| Vec2::new(pos.x - p.x, pos.z - p.z)).unwrap_or(Vec2::ZERO);
        let moved = delta.length();
        rig.last_pos = Some(pos);
        // Идёт лицом по ходу движения, стоя — куда задано в сцене.
        let yaw = if moved > 0.002 && !stance.sit { delta.x.atan2(delta.y) } else { stance.yaw };
        let current = tf.rotation.to_euler(EulerRot::YXZ).0;
        tf.rotation = Quat::from_rotation_y(turn(current, yaw, 0.15));
        let target = if moved > 0.002 { 1.0 } else { 0.0 };
        rig.walk_weight += (target - rig.walk_weight) * 0.2;
        rig.walk_phase += moved * 9.0;
        if rig.walk_weight > 0.01 && !stance.sit {
            pose = pose.blend(&rig::walk(&pose, rig.walk_phase), rig.walk_weight);
        }

        // Настроение — осанка.
        if let Some(m) = mood {
            pose = rig::mood(&pose, m.0, t);
        }

        // Явный жест из сценария.
        let gesture: Option<(GestureKind, f32)> = player.timeline.active().find_map(|i| match steps[i].action {
            Action::Gesture { name, .. } if steps[i].actor == actor.0 => {
                Some((name, player.timeline.progress(i, t).unwrap_or(0.0)))
            }
            _ => None,
        });
        if let Some((g, p)) = gesture {
            pose = rig::gesture(&pose, g, p, t);
        }
        // Телефон в правой руке: рука занята, остальное тело говорит и ходит.
        if let Some((w, front)) = holding.as_ref().and_then(|h| h.0.get(&actor.0)) {
            pose = pose.blend(&rig::hold(&pose, *front), *w);
        }
        // Сидит: ноги согнуты поверх любых жестов и реплик.
        if stance.sit {
            pose = rig::sit(&pose);
        }

        for (joint, entity) in &rig.joints {
            if let Ok(mut jt) = joints.get_mut(*entity) {
                let q = deg(pose.get(*joint));
                jt.rotation = match rig.rest.get(joint) {
                    Some(r) => r.parent.inverse() * q * r.own,
                    None => q,
                };
            }
        }
    }
}

/// Находит кости модели по именам суставов и привязывает к ним позы.
/// Части из `parts` с `attach` крепятся к костям в осях актёра.
#[allow(clippy::too_many_arguments)]
pub fn bind_skins(
    mut commands: Commands,
    actors: Query<(Entity, &PendingSkin)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    transforms: Query<&Transform>,
    spec: Res<crate::scene::SceneSpec>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (actor, pending) in &actors {
        let mut found: HashMap<Joint, Entity> = HashMap::new();
        for d in children.iter_descendants(actor) {
            if let Some(j) = names.get(d).ok().and_then(|n| Joint::from_name(n.as_str())) {
                found.insert(j, d);
            }
        }
        if found.len() < Joint::ALL.len() {
            continue;
        }
        // Поворот узла в осях актёра: произведение локальных поворотов от
        // актёра вниз по иерархии.
        let global = |mut e: Entity| {
            let mut q = Quat::IDENTITY;
            while e != actor {
                q = transforms.get(e).map(|t| t.rotation).unwrap_or_default() * q;
                match parents.get(e) {
                    Ok(p) => e = p.parent(),
                    Err(_) => break,
                }
            }
            q
        };
        let mut rest = HashMap::new();
        for (j, e) in &found {
            let own = global(*e);
            let local = transforms.get(*e).map(|t| t.rotation).unwrap_or_default();
            rest.insert(*j, BoneRest { parent: own * local.inverse(), own });
            commands.entity(*e).insert(RigJoint);
        }
        for o in &pending.parts {
            let joint = o.attach.as_deref().and_then(Joint::from_name);
            let parent = match joint.and_then(|j| found.get(&j).map(|e| (j, *e))) {
                // Рамка с осями актёра в точке кости: смещения части — как
                // у блочного человечка, вверх — это вверх.
                Some((j, bone)) => commands
                    .spawn((Transform::from_rotation(rest[&j].own.inverse()), Visibility::default(), ChildOf(bone)))
                    .id(),
                None => actor,
            };
            crate::scene::spawn_object(&mut commands, parent, o, &spec, &server, &mut meshes, &mut materials);
        }
        let mut rigged = rigged(found);
        rigged.rest = rest;
        commands.entity(actor).insert(rigged).remove::<PendingSkin>();
    }
}
