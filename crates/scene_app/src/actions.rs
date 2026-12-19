//! Обработчики действий сценария: что делает сцена, когда шаг начинается.
//! Новое действие: вариант в `scene_core::Action` + ветка в [`start`].

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use scene_core::{Action, Step};

use crate::scene::{Actor, BubbleHeight, CameraRig, Layout, SceneAssets};

/// Всё, что создано по ходу ролика. При перезапуске удаляется.
#[derive(Component)]
pub struct Spawned;

/// Длинное действие MoveTo: позиция берётся из прогресса шага в timeline.
#[derive(Component)]
pub struct StepTween {
    pub step: usize,
    pub from: Vec3,
    pub to: Vec3,
}

/// Длинное действие Zoom (на камере).
#[derive(Component)]
pub struct ZoomTween {
    pub step: usize,
    pub from: f32,
    pub to: f32,
}

/// Косметическая анимация по времени сцены (появление карточек и т.п.).
#[derive(Component)]
pub struct Tween {
    pub from: Transform,
    pub to: Transform,
    pub start: f32,
    pub duration: f32,
}

/// Реплика Say. Исчезает, когда шаг закончился.
#[derive(Component)]
pub struct Bubble {
    pub step: usize,
}

/// Карточка идеи.
#[derive(Component)]
pub struct Card {
    pub title: String,
}

/// Выбранная карточка.
#[derive(Component)]
pub struct Picked;

/// UI-подпись, которая следует за 3D-объектом.
#[derive(Component)]
pub struct FollowWorld {
    pub entity: Entity,
    pub offset: Vec3,
    /// true — подпись над точкой (реплика), false — по центру (надпись на карточке).
    pub above: bool,
}

#[derive(SystemParam)]
pub struct ActionCtx<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub assets: Res<'w, SceneAssets>,
    pub layout: Res<'w, Layout>,
    pub transforms: Query<'w, 's, &'static Transform, Or<(With<Actor>, With<Card>)>>,
    pub heights: Query<'w, 's, &'static BubbleHeight>,
    pub rigs: Query<'w, 's, &'static CameraRig>,
    pub cards: Query<'w, 's, (Entity, &'static Card, Has<Picked>)>,
}

/// Запустить шаг `index` в момент сцены `now`.
pub fn start(ctx: &mut ActionCtx, index: usize, step: &Step, now: f32) {
    let actor = ctx.assets.actors.get(&step.actor).copied();
    match &step.action {
        Action::Say { text, .. } => say(ctx, index, actor, text),
        Action::MoveTo { x, y, z, .. } => {
            let to = Vec3::new(*x, *y, *z);
            if step.actor == "camera" {
                let camera = ctx.assets.camera;
                if let Ok(rig) = ctx.rigs.get(camera) {
                    let from = rig.target;
                    ctx.commands.entity(camera).insert(StepTween { step: index, from, to });
                }
            } else if let Some(e) = actor {
                let from = ctx.transforms.get(e).map(|t| t.translation).unwrap_or(to);
                ctx.commands.entity(e).insert(StepTween { step: index, from, to });
            } else {
                warn!("MoveTo: нет актёра «{}»", step.actor);
            }
        }
        Action::Zoom { distance, .. } => {
            let camera = ctx.assets.camera;
            if let Ok(rig) = ctx.rigs.get(camera) {
                let from = rig.distance;
                ctx.commands
                    .entity(camera)
                    .insert(ZoomTween { step: index, from, to: *distance });
            }
        }
        Action::SpawnCards { titles } => {
            for (i, title) in titles.iter().enumerate() {
                let pos = ctx.layout.card_position(i, titles.len());
                spawn_card(ctx, title, pos, now + 0.15 * i as f32);
            }
        }
        Action::PickCard { title } => pick_card(ctx, title, now),
        Action::ShowSceneInScene => scene_in_scene(ctx, now),
        // Жест проигрывает humanoid::animate по прогрессу шага.
        Action::Gesture { .. } => {}
    }
}

fn text_font(ctx: &ActionCtx, size: f32) -> TextFont {
    TextFont::from(ctx.assets.font.clone()).with_font_size(size)
}

fn say(ctx: &mut ActionCtx, index: usize, actor: Option<Entity>, text: &str) {
    let font = text_font(ctx, 20.0);
    let mut e = ctx.commands.spawn((
        Spawned,
        Bubble { step: index },
        Text::new(text),
        font,
        TextColor(Color::srgb(0.1, 0.1, 0.12)),
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.92)),
    ));
    match actor {
        Some(target) => {
            let h = ctx.heights.get(target).map(|h| h.0).unwrap_or(1.0);
            e.insert((
                Node {
                    position_type: PositionType::Absolute,
                    max_width: Val::Px(380.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                FollowWorld { entity: target, offset: Vec3::Y * h, above: true },
            ));
        }
        // camera/scene: субтитр внизу экрана.
        None => {
            e.insert(Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(30.0),
                left: Val::Percent(20.0),
                right: Val::Percent(20.0),
                padding: UiRect::all(Val::Px(10.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            });
        }
    }
}

const CARD_SIZE: Vec3 = Vec3::new(1.9, 0.55, 0.05);

fn spawn_card(ctx: &mut ActionCtx, title: &str, pos: Vec3, appear_at: f32) -> Entity {
    let to = Transform::from_translation(pos).with_scale(CARD_SIZE);
    let from = to.with_scale(Vec3::ZERO);
    let card = ctx
        .commands
        .spawn((
            Spawned,
            Card { title: title.to_string() },
            Mesh3d(ctx.assets.card_mesh.clone()),
            MeshMaterial3d(ctx.assets.card_material.clone()),
            from,
            Tween { from, to, start: appear_at, duration: 0.4 },
        ))
        .id();
    let font = text_font(ctx, 15.0);
    ctx.commands.spawn((
        Spawned,
        Text::new(title),
        font,
        TextColor(Color::srgb(0.1, 0.1, 0.15)),
        Node { position_type: PositionType::Absolute, ..default() },
        FollowWorld { entity: card, offset: Vec3::ZERO, above: false },
    ));
    card
}

fn pick_card(ctx: &mut ActionCtx, title: &str, now: f32) {
    let existing: Vec<(Entity, bool)> = ctx
        .cards
        .iter()
        .map(|(e, c, _)| (e, c.title == title))
        .collect();
    let picked = match existing.iter().find(|(_, is)| *is) {
        Some((e, _)) => *e,
        None => {
            warn!("PickCard: карточки «{title}» нет, создаю её");
            let pos = ctx.layout.card_position(0, 1);
            spawn_card(ctx, title, pos, now)
        }
    };
    for (e, is) in existing {
        if !is {
            ctx.commands
                .entity(e)
                .insert(MeshMaterial3d(ctx.assets.card_dimmed.clone()));
        }
    }
    let from = ctx
        .transforms
        .get(picked)
        .copied()
        .unwrap_or(Transform::from_scale(CARD_SIZE));
    let to = Transform::from_translation(ctx.layout.picked).with_scale(CARD_SIZE * 1.2);
    ctx.commands.entity(picked).insert((
        Picked,
        MeshMaterial3d(ctx.assets.card_picked.clone()),
        Tween { from, to, start: now, duration: 0.6 },
    ));
}

/// Заглушка «сцены в сцене»: экран в кадре, внутри по очереди
/// появляются уменьшенные пол, Алексей и куб. Позже здесь будет
/// рендер второй камеры в текстуру.
fn scene_in_scene(ctx: &mut ActionCtx, now: f32) {
    // Невыбранные карточки уходят, чтобы освободить место экрану.
    let leaving: Vec<Entity> = ctx.cards.iter().filter(|(_, _, p)| !p).map(|(e, _, _)| e).collect();
    for e in leaving {
        if let Ok(&from) = ctx.transforms.get(e) {
            let to = from.with_scale(Vec3::ZERO);
            ctx.commands.entity(e).insert(Tween { from, to, start: now, duration: 0.4 });
        }
    }
    let a = &ctx.assets;
    let root_to = ctx.layout.screen;
    let root_from = root_to.with_scale(Vec3::ZERO);

    // (меш, материал, итоговый transform), появляются по порядку.
    let pop = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform, delay: f32| {
        (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            t.with_scale(Vec3::ZERO),
            Tween { from: t.with_scale(Vec3::ZERO), to: t, start: now + delay, duration: 0.35 },
        )
    };
    let parts = [
        // экран и рамка
        pop(&a.cube_mesh, &a.screen_material, Transform::from_scale(Vec3::new(2.8, 1.7, 0.04)), 0.0),
        pop(&a.cube_mesh, &a.frame_material, Transform::from_xyz(0.0, 0.87, 0.0).with_scale(Vec3::new(2.9, 0.06, 0.08)), 0.1),
        pop(&a.cube_mesh, &a.frame_material, Transform::from_xyz(0.0, -0.87, 0.0).with_scale(Vec3::new(2.9, 0.06, 0.08)), 0.1),
        pop(&a.cube_mesh, &a.frame_material, Transform::from_xyz(-1.42, 0.0, 0.0).with_scale(Vec3::new(0.06, 1.8, 0.08)), 0.1),
        pop(&a.cube_mesh, &a.frame_material, Transform::from_xyz(1.42, 0.0, 0.0).with_scale(Vec3::new(0.06, 1.8, 0.08)), 0.1),
        // мини-сцена: пол, Алексей, куб
        pop(&a.cube_mesh, &a.ground_material, Transform::from_xyz(0.0, -0.6, 0.15).with_scale(Vec3::new(2.4, 0.03, 0.4)), 0.6),
        pop(&a.capsule_mesh, &a.aleksey_material, Transform::from_xyz(-0.5, -0.33, 0.2).with_scale(Vec3::splat(0.3)), 1.2),
        pop(&a.sphere_mesh, &a.skin_material, Transform::from_xyz(-0.5, -0.07, 0.2).with_scale(Vec3::splat(0.15)), 1.5),
        pop(&a.cube_mesh, &a.cube_material, Transform::from_xyz(0.35, 0.0, 0.2).with_scale(Vec3::splat(0.18)), 2.0),
    ];
    ctx.commands
        .spawn((
            Spawned,
            root_from,
            Visibility::default(),
            Tween { from: root_from, to: root_to, start: now, duration: 0.5 },
        ))
        .with_children(|p| {
            for part in parts {
                p.spawn(part);
            }
        });
}
