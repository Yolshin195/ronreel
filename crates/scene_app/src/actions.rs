//! Обработчики действий сценария: что делает сцена, когда шаг начинается.
//! Новое действие: вариант в `scene_core::Action` + ветка в [`start`].

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use scene_core::{Action, Step};

use crate::scene::{self, Actor, BubbleHeight, CameraRig, Layout, SceneAssets};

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

/// Предмет из кучи недоделок.
#[derive(Component)]
pub struct PileProp;

/// Подпись предмета из кучи.
#[derive(Component)]
pub struct PileLabel;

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
    pub transforms: Query<'w, 's, &'static Transform, Or<(With<Actor>, With<Card>, With<PileProp>)>>,
    pub pile: Query<'w, 's, Entity, With<PileProp>>,
    pub pile_labels: Query<'w, 's, Entity, With<PileLabel>>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub materials: ResMut<'w, Assets<StandardMaterial>>,
    pub heights: Query<'w, 's, &'static BubbleHeight>,
    pub rigs: Query<'w, 's, &'static CameraRig>,
    pub cards: Query<'w, 's, (Entity, &'static Card, Has<Picked>)>,
    pub server: Res<'w, AssetServer>,
    pub library: Res<'w, crate::models::ModelLibrary>,
    pub stances: Query<'w, 's, &'static crate::humanoid::Stance>,
    pub rigged: Query<'w, 's, (), With<crate::humanoid::Rigged>>,
    pub nav: Res<'w, crate::scene::Nav>,
    pub spec: Res<'w, crate::scene::SceneSpec>,
}

/// Путь `Path`: точки ломаной, позиция — по прогрессу шага.
#[derive(Component)]
pub struct PathTween {
    pub step: usize,
    pub points: Vec<Vec3>,
}

/// Посадка и вставание: плавный переход точки актёра.
#[derive(Component)]
pub struct SeatTween {
    pub from: Vec3,
    pub to: Vec3,
    pub start: f32,
    pub duration: f32,
}

/// Камера: новый кадр (сразу или плавно за шаг `step`).
#[derive(Component)]
pub struct ShotTween {
    pub step: Option<usize>,
    pub from: (Vec3, Vec3, f32, f32),
    pub to: (Vec3, Vec3, f32, f32),
}

/// Сидящий куб: центр над точкой сиденья.
const CUBE_SEAT_LIFT: f32 = 0.78;

/// Запустить шаг `index` в момент сцены `now`.
pub fn start(ctx: &mut ActionCtx, index: usize, step: &Step, now: f32) {
    let actor = ctx.assets.actors.get(&step.actor).copied();
    match &step.action {
        Action::Say { text, .. } => say(ctx, index, actor, text, now),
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
        Action::SpawnPile { items, at } => {
            let center = at.map(|(x, y, z)| Vec3::new(x, y, z)).unwrap_or(ctx.layout.pile);
            spawn_pile(ctx, items, center, now);
        }
        Action::PushPile { x, z, duration } => push_pile(ctx, Vec3::new(*x, 0.0, *z), *duration, now),
        Action::NewIdea { title } => new_idea(ctx, title, actor, now),
        Action::Path { points, .. } => {
            if let Some(e) = actor {
                let points = points.iter().map(|p| Vec3::new(p.0, p.1, p.2)).collect();
                ctx.commands.entity(e).remove::<(SeatTween, StepTween)>().insert(PathTween { step: index, points });
            }
        }
        Action::Sit { seat } => sit(ctx, actor, seat, now),
        Action::Stand => stand(ctx, actor, now),
        Action::Face { yaw } => {
            if let Some(e) = actor {
                if let Ok(st) = ctx.stances.get(e) {
                    let mut st = st.clone();
                    st.yaw = yaw.to_radians();
                    ctx.commands.entity(e).insert(st);
                }
            }
        }
        Action::Mood { mood } => {
            if let Some(e) = actor {
                ctx.commands.entity(e).insert(crate::humanoid::ActorMood(*mood));
            }
        }
        Action::Cut { view } => {
            let views = &ctx.spec.def.views;
            match views.get(view) {
                Some(v) => {
                    let c = v.get(ctx.spec.format);
                    let to = (scene::v3(c.target), scene::v3(c.direction).normalize(), c.distance, c.fov.unwrap_or(45.0));
                    let camera = ctx.assets.camera;
                    ctx.commands.entity(camera).remove::<(ZoomTween, StepTween)>().insert(ShotTween { step: None, from: to, to });
                }
                None => warn!("Cut: нет точки съёмки «{view}»"),
            }
        }
        Action::Shot { target, direction, distance, fov, .. } => {
            let camera = ctx.assets.camera;
            if let Ok(rig) = ctx.rigs.get(camera) {
                let from = (rig.target, rig.dir, rig.distance, f32::NAN);
                let to = (scene::v3(*target), scene::v3(*direction).normalize(), *distance, fov.unwrap_or(f32::NAN));
                ctx.commands.entity(camera).remove::<(ZoomTween, StepTween)>().insert(ShotTween { step: Some(index), from, to });
            }
        }
        Action::Follow { actor: who } => {
            let target = who.as_ref().and_then(|n| ctx.assets.actors.get(n).copied());
            ctx.commands
                .entity(ctx.assets.camera)
                .remove::<(ZoomTween, StepTween, ShotTween)>()
                .insert(crate::scene::FollowRequest(target));
        }
        Action::Camcorder { op } => {
            let (who, op) = (step.actor.clone(), op.clone());
            ctx.commands.queue(move |w: &mut World| match w.get_resource_mut::<crate::camcorder::Camcorder>() {
                Some(mut cam) => cam.push(who, op),
                None => warn!("Camcorder: камера для роликов есть только в живом режиме (--play)"),
            });
        }
        Action::WalkTo { .. } | Action::LookAt { .. } | Action::Drive { .. } => {
            warn!("{}: команду должен был разобрать режиссёр", step.action.name());
        }
    }
}

fn sit(ctx: &mut ActionCtx, actor: Option<Entity>, seat: &str, now: f32) {
    let Some(e) = actor else { return };
    let Some(s) = ctx.nav.0.seats.get(seat).cloned() else {
        warn!("Sit: нет места «{seat}»");
        return;
    };
    let rigged = ctx.rigged.get(e).is_ok();
    let from = ctx.transforms.get(e).map(|t| t.translation).unwrap_or_default();
    let mut to = Vec3::new(s.at.0, s.at.1, s.at.2);
    if !rigged {
        to.y += CUBE_SEAT_LIFT;
    }
    let mut st = ctx.stances.get(e).cloned().unwrap_or_default();
    st.sit = rigged;
    st.seat = Some(seat.to_string());
    st.yaw = s.yaw.to_radians();
    ctx.commands.entity(e).remove::<PathTween>().insert((
        st,
        SeatTween { from, to, start: now, duration: Action::SEAT_SECONDS },
    ));
}

fn stand(ctx: &mut ActionCtx, actor: Option<Entity>, now: f32) {
    let Some(e) = actor else { return };
    let mut st = ctx.stances.get(e).cloned().unwrap_or_default();
    let Some(seat) = st.seat.take().and_then(|s| ctx.nav.0.seats.get(&s).cloned()) else {
        st.sit = false;
        ctx.commands.entity(e).insert(st);
        return;
    };
    st.sit = false;
    let from = ctx.transforms.get(e).map(|t| t.translation).unwrap_or_default();
    let y = ctx.nav.0.floor(seat.stand) + st.hover;
    let to = Vec3::new(seat.stand.0, y, seat.stand.1);
    ctx.commands.entity(e).insert((st, SeatTween { from, to, start: now, duration: Action::SEAT_SECONDS }));
}

fn text_font(ctx: &ActionCtx, size: f32) -> TextFont {
    TextFont::from(ctx.assets.font.clone()).with_font_size(size)
}

fn say(ctx: &mut ActionCtx, index: usize, actor: Option<Entity>, text: &str, now: f32) {
    let font = text_font(ctx, 20.0);
    let mut e = ctx.commands.spawn((
        Spawned,
        Bubble { step: index },
        crate::alive::PopIn { start: now },
        UiTransform::default(),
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

/// Во сколько раз предметы кучи крупнее «настоящего» размера: так их видно
/// рядом с человечком ростом 1.85 м.
const PILE_SCALE: f32 = 1.8;

/// Куча недоделок: предметы падают на пол по очереди, над каждым подпись.
fn spawn_pile(ctx: &mut ActionCtx, items: &[scene_core::PileItem], center: Vec3, now: f32) {
    let layout = scene_core::props::pile_layout(items.len());
    for (i, (item, ((x, y, z), yaw))) in items.iter().zip(layout).enumerate() {
        let to = Transform::from_translation(center + Vec3::new(x, y, z) * PILE_SCALE)
            .with_rotation(Quat::from_rotation_y(yaw.to_radians()))
            .with_scale(Vec3::splat(PILE_SCALE));
        // Падает сверху и «вырастает».
        let from = to.with_translation(to.translation + Vec3::Y * 0.8).with_scale(Vec3::splat(0.01));
        let root = ctx
            .commands
            .spawn((
                Spawned,
                PileProp,
                from,
                Visibility::default(),
                Tween { from, to, start: now + 0.12 * i as f32, duration: 0.35 },
            ))
            .id();
        // Готовая модель предмета из библиотеки, если есть: вписывается в
        // габариты предмета из фигур.
        let model = item.prop.model_name();
        if ctx.library.has(model) {
            let (w, h, d) = scene_core::props::prop_size(item.prop);
            let holder = ctx.commands.spawn((Transform::from_xyz(0.0, h / 2.0, 0.0), Visibility::default(), ChildOf(root))).id();
            crate::models::spawn_model(&mut ctx.commands, &ctx.server, holder, model, Some(Vec3::new(w, h, d)));
        } else {
            spawn_prop_parts(ctx, item.prop, root);
        }
        let font = text_font(ctx, 13.0);
        ctx.commands.spawn((
            Spawned,
            PileLabel,
            Text::new(item.title.clone()),
            font,
            TextColor(Color::srgb(0.12, 0.1, 0.1)),
            BackgroundColor(Color::srgba(1.0, 0.97, 0.88, 0.9)),
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            // Подпись прямо над предметом.
            FollowWorld {
                entity: root,
                offset: Vec3::Y * PILE_SCALE * (scene_core::props::prop_height(item.prop) + 0.04),
                above: true,
            },
        ));
    }
}

/// Отодвинуть кучу: предметы съезжают и кувыркаются, подписи исчезают.
fn push_pile(ctx: &mut ActionCtx, offset: Vec3, duration: f32, now: f32) {
    for e in &ctx.pile_labels {
        ctx.commands.entity(e).despawn();
    }
    let props: Vec<Entity> = ctx.pile.iter().collect();
    for (i, e) in props.into_iter().enumerate() {
        let Ok(&from) = ctx.transforms.get(e) else { continue };
        let k = i as f32;
        let jitter = Vec3::new((k * 1.7).sin() * 0.3, 0.0, (k * 2.3).cos() * 0.3);
        let spin = Quat::from_euler(EulerRot::YXZ, 1.5 + k * 0.7, 0.0, if i % 2 == 0 { 1.2 } else { -0.9 });
        let mut to = from;
        to.translation = from.translation + offset + jitter;
        to.translation.y = 0.12 * PILE_SCALE;
        to.rotation = spin * from.rotation;
        ctx.commands.entity(e).insert(Tween { from, to, start: now + 0.05 * k, duration });
    }
}

/// Новая идея: светящаяся карточка вылетает от актёра и встаёт в центр.
fn new_idea(ctx: &mut ActionCtx, title: &str, actor: Option<Entity>, now: f32) {
    let start = actor
        .and_then(|e| ctx.transforms.get(e).ok())
        .map(|t| t.translation)
        .unwrap_or(ctx.layout.picked);
    let card = spawn_card(ctx, title, start, now);
    let from = Transform::from_translation(start).with_scale(Vec3::splat(0.01));
    let to = Transform::from_translation(ctx.layout.picked).with_scale(CARD_SIZE * 1.2);
    ctx.commands.entity(card).insert((
        Picked,
        MeshMaterial3d(ctx.assets.card_picked.clone()),
        from,
        Tween { from, to, start: now, duration: 0.8 },
    ));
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

/// Предмет из фигур-заглушек (когда модели нет).
fn spawn_prop_parts(ctx: &mut ActionCtx, kind: scene_core::PropKind, root: Entity) {
    for part in scene_core::props::prop_parts(kind) {
        let emissive = part.emissive.map(|e| LinearRgba::rgb(e.0, e.1, e.2)).unwrap_or(LinearRgba::BLACK);
        let mesh = ctx.meshes.add(scene::shape_mesh(part.shape));
        let mat = ctx.materials.add(StandardMaterial {
            base_color: scene::srgb(part.color.rgb()),
            emissive,
            perceptual_roughness: 0.8,
            ..default()
        });
        ctx.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), scene::object_transform(&part), ChildOf(root)));
    }
}
