//! Вторичная анимация актёров без скелета (куб и т.п.), как в мультфильмах:
//! парит, наклоняется по ходу движения, вытягивается на скорости и
//! сплющивается при остановке (пружина), подпрыгивает, когда говорит.
//! Плюс «выпрыгивание» реплик.

use bevy::prelude::*;
use scene_core::Action;

use crate::player::Player;
use crate::scene::Actor;

/// Тело актёра без скелета: дочерняя точка, которую качает анимация.
/// Позиция самого актёра (сценарий, MoveTo) не трогается.
#[derive(Component, Default)]
pub struct Body {
    last_pos: Option<Vec3>,
    last_time: f32,
    velocity: Vec3,
    /// Пружина растяжения: значение и скорость.
    stretch: f32,
    stretch_v: f32,
}

/// Реплика появляется с отскоком.
#[derive(Component)]
pub struct PopIn {
    pub start: f32,
}

pub fn animate(
    player: Res<Player>,
    actors: Query<(&Actor, &GlobalTransform, &Children)>,
    mut bodies: Query<(&mut Body, &mut Transform)>,
    speaking: Option<Res<crate::camcorder::Speaking>>,
) {
    let t = player.time;
    let steps = player.timeline.steps();
    for (actor, gt, children) in &actors {
        for child in children.iter() {
            let Ok((mut body, mut tf)) = bodies.get_mut(child) else { continue };
            let pos = gt.translation();
            let dt = (t - body.last_time).clamp(0.0, 0.1);
            body.last_time = t;
            if dt > 0.0 {
                let v = body.last_pos.map(|p| (pos - p) / dt).unwrap_or(Vec3::ZERO);
                // Сглаживаем скорость, чтобы наклон не дёргался.
                body.velocity = body.velocity.lerp(v, (dt * 12.0).min(1.0));
            } else if t == 0.0 {
                *body = Body::default();
            }
            body.last_pos = Some(pos);

            // Пружина: на скорости тянется вверх по ходу, при остановке
            // проскакивает в сплющивание и успокаивается.
            let speed = body.velocity.length();
            let target = (speed / 3.0).min(1.0) * 0.14;
            let (k, damping) = (160.0, 9.0);
            let a = k * (target - body.stretch) - damping * body.stretch_v;
            body.stretch_v += a * dt;
            body.stretch += body.stretch_v * dt;
            let s = body.stretch.clamp(-0.18, 0.25);

            // Говорит — подпрыгивает в такт словам.
            let talking = player.timeline.active().any(|i| {
                steps[i].actor == actor.0 && matches!(steps[i].action, Action::Say { .. })
            });
            // Со звуком — тем выше, чем громче слово.
            let loud = speaking.as_ref().and_then(|s| s.0.get(&actor.0).copied());
            let hop = loud.map(|l| 0.015 + 0.05 * l).unwrap_or(0.05);
            let talk = if talking { (t * 8.0).sin().abs() * hop } else { 0.0 };

            // Парит: медленно вверх-вниз и чуть покачивается.
            let tau = std::f32::consts::TAU;
            let hover = 0.04 * (tau * t / 2.4).sin();
            let sway = 2.5_f32.to_radians() * (tau * t / 3.1).sin();

            // Наклон вперёд по ходу движения.
            let flat = Vec3::new(body.velocity.x, 0.0, body.velocity.z);
            let lean = (flat.length() / 3.0).min(1.0) * 14.0_f32.to_radians();
            let axis = Vec3::Y.cross(flat).normalize_or_zero();
            let lean_q = if axis == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_axis_angle(axis, lean) };

            tf.translation = Vec3::Y * (hover + talk);
            tf.rotation = lean_q * Quat::from_rotation_z(sway);
            tf.scale = Vec3::new(1.0 - s * 0.5, 1.0 + s, 1.0 - s * 0.5);
        }
    }
}

pub fn pop_in(player: Res<Player>, mut q: Query<(&PopIn, &mut UiTransform)>) {
    for (p, mut ui) in &mut q {
        let k = ((player.time - p.start) / 0.28).clamp(0.0, 1.0);
        let s = 0.5 + 0.5 * scene_core::ease_out_back(k);
        ui.scale = Vec2::splat(s);
    }
}

/// Актёр без скелета (куб) поворачивается по ходу движения, а стоя — туда,
/// куда велено (`Face`, `LookAt`, место на лавке).
pub fn face(
    mut q: Query<(&mut Transform, &crate::humanoid::Stance, &mut Facing), (With<Actor>, Without<crate::humanoid::Rigged>)>,
) {
    for (mut tf, st, mut f) in &mut q {
        let pos = tf.translation;
        let delta = f.last.map(|p| Vec2::new(pos.x - p.x, pos.z - p.z)).unwrap_or(Vec2::ZERO);
        f.last = Some(pos);
        let yaw = if delta.length() > 0.004 { delta.x.atan2(delta.y) } else { st.yaw };
        let current = tf.rotation.to_euler(EulerRot::YXZ).0;
        tf.rotation = Quat::from_rotation_y(crate::humanoid::turn(current, yaw, 0.12));
    }
}

/// Последняя позиция для поворота куба.
#[derive(Component, Default)]
pub struct Facing {
    last: Option<Vec3>,
}

/// Настроение куба — цвет свечения тела (часть с именем `body`).
pub fn mood_glow(
    actors: Query<(&crate::humanoid::ActorMood, &Children), (With<Actor>, Changed<crate::humanoid::ActorMood>)>,
    children: Query<&Children>,
    parts: Query<(&Name, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    use scene_core::Mood;
    for (mood, kids) in &actors {
        let (base, glow) = match mood.0 {
            Mood::Neutral => ((0.3, 0.95, 0.85), (0.4, 2.2, 1.9)),
            Mood::Happy => ((1.0, 0.9, 0.35), (2.4, 1.9, 0.5)),
            Mood::Sad => ((0.35, 0.5, 0.95), (0.4, 0.7, 2.2)),
            Mood::Thinking => ((0.7, 0.5, 1.0), (1.4, 0.8, 2.4)),
            Mood::Surprised => ((1.0, 1.0, 1.0), (2.2, 2.2, 2.4)),
            Mood::Angry => ((1.0, 0.35, 0.3), (2.6, 0.5, 0.3)),
        };
        let mut stack: Vec<Entity> = kids.iter().collect();
        while let Some(e) = stack.pop() {
            if let Ok((name, m)) = parts.get(e) {
                if name.as_str() == "body" {
                    if let Some(mut mat) = materials.get_mut(&m.0) {
                        mat.base_color = Color::srgb(base.0, base.1, base.2);
                        mat.emissive = LinearRgba::rgb(glow.0, glow.1, glow.2);
                    }
                }
            }
            if let Ok(c) = children.get(e) {
                stack.extend(c.iter());
            }
        }
    }
}
