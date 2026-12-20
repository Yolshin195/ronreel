//! Timeline-плеер как Bevy-плагин: время сцены, запуск шагов,
//! длинные действия, пауза и перезапуск.

use bevy::prelude::*;
use scene_core::{ease_in_out, ease_in_out_back, ease_out_back, smoother, Scenario, Timeline};

use crate::actions::{self, ActionCtx, Bubble, FollowWorld, Spawned, StepTween, Tween, ZoomTween};
use crate::scene::{self, Actor, CameraRig, InitialTransform, SceneAssets};

pub struct ScenarioPlugin {
    pub scenario: Scenario,
}

impl Plugin for ScenarioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Player {
            title: self.scenario.title.clone(),
            length: self.scenario.length(),
            timeline: Timeline::new(&self.scenario),
            time: 0.0,
            paused: false,
        })
        .add_systems(Startup, (scene::setup, spawn_hud).chain())
        .add_systems(
            Update,
            (
                controls,
                tick,
                (apply_step_tweens, apply_zoom, apply_tweens, despawn_finished_bubbles),
                (crate::humanoid::bind_skins, crate::humanoid::animate, crate::alive::animate, crate::alive::pop_in).chain(),
                scene::camera_rig,
                (follow_world, update_hud),
            )
                .chain(),
        );
    }
}

/// Состояние проигрывания.
#[derive(Resource)]
pub struct Player {
    pub title: String,
    pub length: f32,
    pub timeline: Timeline,
    /// Время сцены в секундах (не идёт на паузе).
    pub time: f32,
    pub paused: bool,
}

/// Двигает время и запускает шаги, до которых оно дошло.
fn tick(
    mut player: ResMut<Player>,
    time: Res<Time>,
    rec: Option<Res<crate::record::Recorder>>,
    mut ctx: ActionCtx,
) {
    if !player.paused {
        // При записи время идёт ровными шагами, а не по часам.
        player.time += match &rec {
            Some(r) if r.advancing() => r.dt(),
            Some(_) => 0.0,
            None => time.delta_secs(),
        };
    }
    let now = player.time;
    let fired = player.timeline.advance(now);
    for i in fired {
        let step = player.timeline.steps()[i].clone();
        info!("t={now:.2} {} {}", step.actor, step.action.name());
        actions::start(&mut ctx, i, &step, now);
    }
}

fn apply_step_tweens(
    player: Res<Player>,
    mut q: Query<(&StepTween, &mut Transform, Option<&mut CameraRig>, Has<crate::humanoid::Rigged>)>,
) {
    for (tw, mut t, rig, walks) in &mut q {
        let Some(p) = player.timeline.progress(tw.step, player.time) else { continue };
        match rig {
            // Камера трогается и останавливается мягко, без рывка.
            Some(mut rig) => rig.target = tw.from.lerp(tw.to, smoother(p)),
            // Человечек идёт ногами: ровный ход.
            None if walks => t.translation = tw.from.lerp(tw.to, ease_in_out(p)),
            // Куб: замах назад перед рывком и доводка в конце.
            None => t.translation = tw.from.lerp(tw.to, ease_in_out_back(p)),
        }
    }
}

fn apply_zoom(player: Res<Player>, mut q: Query<(&ZoomTween, &mut CameraRig)>) {
    for (z, mut rig) in &mut q {
        if let Some(p) = player.timeline.progress(z.step, player.time) {
            rig.distance = scene_core::lerp(z.from, z.to, smoother(p));
        }
    }
}

fn apply_tweens(player: Res<Player>, mut q: Query<(&Tween, &mut Transform)>) {
    for (tw, mut t) in &mut q {
        let p = ((player.time - tw.start) / tw.duration.max(1e-3)).clamp(0.0, 1.0);
        // Появление из нуля — с отскоком, остальное — плавно.
        let appears = tw.from.scale.max_element() < 0.25 * tw.to.scale.max_element();
        let k = if appears { ease_out_back(p) } else { smoother(p) };
        t.translation = tw.from.translation.lerp(tw.to.translation, k);
        t.rotation = tw.from.rotation.slerp(tw.to.rotation, k.clamp(0.0, 1.0));
        t.scale = tw.from.scale.lerp(tw.to.scale, k);
    }
}

fn despawn_finished_bubbles(
    mut commands: Commands,
    player: Res<Player>,
    q: Query<(Entity, &Bubble)>,
) {
    for (e, b) in &q {
        if player.timeline.progress(b.step, player.time) == Some(1.0) {
            commands.entity(e).despawn();
        }
    }
}

/// Ставит UI-подписи над 3D-объектами.
fn follow_world(
    ui_scale: Res<UiScale>,
    cams: Query<(&Camera, &GlobalTransform), With<CameraRig>>,
    targets: Query<&GlobalTransform>,
    mut nodes: Query<(&FollowWorld, &mut Node, &ComputedNode, &mut Visibility)>,
) {
    let Ok((camera, cam_gt)) = cams.single() else { return };
    for (f, mut node, computed, mut vis) in &mut nodes {
        let Ok(gt) = targets.get(f.entity) else { continue };
        // Не показываем подпись, пока объект ещё «вырастает».
        let shown = gt.scale().x > 0.3 || f.above;
        let Ok(p) = camera.world_to_viewport(cam_gt, gt.translation() + f.offset) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = if shown { Visibility::Inherited } else { Visibility::Hidden };
        // Интерфейс раскладывается внутри viewport камеры: убираем его
        // сдвиг в окне, а Val::Px умножается на UiScale — делим на него.
        let origin = camera.logical_viewport_rect().map(|r| r.min).unwrap_or(Vec2::ZERO);
        let p = (p - origin) / ui_scale.0;
        let size = computed.size() * computed.inverse_scale_factor;
        node.left = Val::Px(p.x - size.x / 2.0);
        node.top = Val::Px(if f.above { p.y - size.y } else { p.y - size.y / 2.0 });
    }
}

#[derive(Component)]
struct Hud;

fn spawn_hud(
    mut commands: Commands,
    assets: Res<SceneAssets>,
    shots: Option<Res<crate::shots::Shots>>,
    rec: Option<Res<crate::record::Recorder>>,
) {
    // В кадрах для ролика служебной строки быть не должно.
    if shots.is_some() || rec.is_some() {
        return;
    }
    commands.spawn((
        Hud,
        Text::new(""),
        TextFont::from(assets.font.clone()).with_font_size(16.0),
        TextColor(Color::srgb(0.8, 0.85, 0.9)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(10.0),
            ..default()
        },
    ));
}

fn update_hud(player: Res<Player>, mut q: Query<&mut Text, With<Hud>>) {
    let state = if player.timeline.finished() {
        " · конец"
    } else if player.paused {
        " · пауза"
    } else {
        ""
    };
    for mut text in &mut q {
        text.0 = format!(
            "{}\nt = {:.1} / {:.1} с{state}\nПробел — пауза, R — заново",
            player.title, player.time, player.length
        );
    }
}

/// Пробел — пауза, R — сначала.
fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut player: ResMut<Player>,
    spawned: Query<Entity, With<Spawned>>,
    mut actors: Query<(Entity, &InitialTransform, &mut Transform), With<Actor>>,
    mut rigs: Query<(Entity, &mut CameraRig)>,
) {
    if keys.just_pressed(KeyCode::Space) {
        player.paused = !player.paused;
    }
    if !keys.just_pressed(KeyCode::KeyR) {
        return;
    }
    for e in &spawned {
        commands.entity(e).despawn();
    }
    for (e, init, mut t) in &mut actors {
        *t = init.0;
        commands.entity(e).remove::<(StepTween, Tween)>();
    }
    for (e, mut rig) in &mut rigs {
        rig.distance = rig.initial_distance;
        rig.target = rig.initial_target;
        commands.entity(e).remove::<(StepTween, ZoomTween)>();
    }
    player.timeline.reset();
    player.time = 0.0;
    player.paused = false;
}
