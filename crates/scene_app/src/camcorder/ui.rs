//! Что видит человек в окне: телефон в углу (домашний экран и приложение
//! «Камера»), строка состояния, клавиши. И субтитры в самом ролике.
//!
//! Снимать телефон умеет и без этого файла: здесь только кнопки и надписи,
//! все они отдают те же команды `CamOp`. Новое приложение — вариант в `App`,
//! значок на домашнем экране и свой экран рядом с экраном камеры.

use bevy::prelude::*;
use bevy::time::Real;
use bevy::ui::RelativeCursorPosition;
use scene_core::camcorder::CamOp;
use scene_core::Action;

use super::{sound, Aim, PhoneApp, Camcorder, Mic, Phase};
use crate::live::Live;
use crate::player::Player;
use crate::scene::{Actor, SceneAssets};

/// Экран телефона в углу окна.
const SCREEN: (f32, f32) = (180.0, 320.0);

#[derive(Component)]
pub struct Frame;
#[derive(Component)]
pub struct Screen;
#[derive(Component)]
pub struct HomeScreen;
#[derive(Component)]
pub struct Icon(PhoneApp);
#[derive(Component)]
pub struct Status;
#[derive(Component)]
pub struct Shutter;
#[derive(Component)]
pub struct Flash;
#[derive(Component)]
pub struct Hud;
#[derive(Component)]
pub struct SubtitleText;
#[derive(Component)]
pub struct SubtitleBox;

fn font(assets: &SceneAssets, size: f32) -> TextFont {
    TextFont::from(assets.font.clone()).with_font_size(size)
}

pub fn spawn(commands: &mut Commands, assets: &SceneAssets, image: Handle<Image>, clip_camera: Entity) {
    let absolute = |f: &dyn Fn(&mut Node)| {
        let mut n = Node { position_type: PositionType::Absolute, ..default() };
        f(&mut n);
        n
    };
    // Телефон в углу.
    commands
        .spawn((
            Frame,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(14.0),
                top: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(7.0), Val::Px(16.0)),
                border: UiRect::all(Val::Px(4.0)),
                border_radius: BorderRadius::all(Val::Px(24.0)),
                ..default()
            },
            BorderColor::all(Color::srgb(0.93, 0.52, 0.20)),
            BackgroundColor(Color::srgb(0.03, 0.04, 0.06)),
        ))
        .with_children(|p| {
            p.spawn((
                Screen,
                ImageNode::new(image),
                Node { width: Val::Px(SCREEN.0), height: Val::Px(SCREEN.1), overflow: Overflow::clip(), ..default() },
            ))
            .with_children(|p| {
                p.spawn((
                    Status,
                    Text::new(""),
                    font(assets, 12.0),
                    TextColor(Color::WHITE),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
                    absolute(&|n| {
                        n.top = Val::Px(6.0);
                        n.left = Val::Px(6.0);
                        n.padding = UiRect::axes(Val::Px(6.0), Val::Px(2.0));
                        n.border_radius = BorderRadius::all(Val::Px(6.0));
                    }),
                ));
                // Кнопка съёмки: круг в кольце, во время записи — красный.
                p.spawn(absolute(&|n| {
                    n.bottom = Val::Px(10.0);
                    n.width = Val::Percent(100.0);
                    n.justify_content = JustifyContent::Center;
                }))
                .with_children(|p| {
                    p.spawn((
                        Shutter,
                        RelativeCursorPosition::default(),
                        Node {
                            width: Val::Px(34.0),
                            height: Val::Px(34.0),
                            border: UiRect::all(Val::Px(4.0)),
                            border_radius: BorderRadius::all(Val::Px(17.0)),
                            ..default()
                        },
                        BorderColor::all(Color::WHITE),
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.35)),
                    ));
                });
                // Домашний экран закрывает кадр, пока камера не открыта.
                p.spawn((
                    HomeScreen,
                    absolute(&|n| {
                        n.width = Val::Percent(100.0);
                        n.height = Val::Percent(100.0);
                        n.padding = UiRect::all(Val::Px(16.0));
                        n.column_gap = Val::Px(14.0);
                        n.row_gap = Val::Px(14.0);
                        n.flex_wrap = FlexWrap::Wrap;
                        n.align_content = AlignContent::FlexStart;
                    }),
                    BackgroundColor(Color::srgb(0.16, 0.30, 0.42)),
                ))
                .with_children(|p| icon(p, assets, PhoneApp::Camera, "Камера", Color::srgb(0.93, 0.52, 0.20)));
                p.spawn((
                    Flash,
                    absolute(&|n| {
                        n.width = Val::Percent(100.0);
                        n.height = Val::Percent(100.0);
                    }),
                    BackgroundColor(Color::NONE),
                ));
            });
        });
    commands.spawn((
        Hud,
        Text::new(""),
        font(assets, 16.0),
        TextColor(Color::WHITE),
        BackgroundColor(Color::srgba(0.05, 0.06, 0.1, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(10.0),
            max_width: Val::Percent(70.0),
            padding: UiRect::all(Val::Px(8.0)),
            ..default()
        },
    ));
    // Субтитр — только в ролике.
    commands
        .spawn((
            SubtitleBox,
            UiTargetCamera(clip_camera),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                // Нижние 35% кадра и края Reels, TikTok и Shorts закрывают
                // подписью и кнопками, поэтому субтитр выше и уже.
                bottom: Val::Percent(37.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                SubtitleText,
                Text::new(""),
                TextFont::from(assets.font.clone()),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
                BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.72)),
                Node { max_width: Val::Percent(74.0), ..default() },
            ));
        });
}

/// Значок приложения: цветная плитка с кругом-объективом и подпись.
fn icon(p: &mut ChildSpawnerCommands, assets: &SceneAssets, app: PhoneApp, name: &str, color: Color) {
    p.spawn((
        Icon(app),
        RelativeCursorPosition::default(),
        Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(3.0), ..default() },
    ))
    .with_children(|p| {
        p.spawn((
            Node {
                width: Val::Px(44.0),
                height: Val::Px(44.0),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(color),
        ))
        .with_children(|p| {
            p.spawn((
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(24.0),
                    border: UiRect::all(Val::Px(4.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.95, 0.90, 0.78)),
                BackgroundColor(Color::srgb(0.03, 0.04, 0.06)),
            ));
        });
        p.spawn((Text::new(name), font(assets, 11.0), TextColor(Color::WHITE)));
    });
}

/// Щелчки по экрану телефона: значок открывает приложение, круглая кнопка
/// начинает и заканчивает видео.
pub fn tap(
    mouse: Res<ButtonInput<MouseButton>>,
    mut cam: ResMut<Camcorder>,
    icons: Query<(&Icon, &RelativeCursorPosition)>,
    shutter: Query<&RelativeCursorPosition, With<Shutter>>,
) {
    if !mouse.just_pressed(MouseButton::Left) || cam.pocket || cam.finder == 0 {
        return;
    }
    if cam.app == PhoneApp::Home {
        if let Some((icon, _)) = icons.iter().find(|i| i.1.cursor_over()) {
            cam.app = icon.0;
        }
    } else if shutter.iter().any(|s| s.cursor_over()) {
        let op = if matches!(cam.film, Phase::Idle) { CamOp::Start { countdown: None } } else { CamOp::Stop };
        cam.push("camera".into(), op);
    }
}

/// T — достать или убрать телефон, C — взять или поставить на штатив,
/// R — видео, пробел — фото, X — другая камера, G — кого снимать,
/// M — как камера двигается, Z — крупность, H — домашний экран.
#[allow(clippy::too_many_arguments)]
pub fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    mut cam: ResMut<Camcorder>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    actors: Query<&Actor>,
    time: Res<Time<Real>>,
) {
    let me = live.player.clone();
    let mine = cam.holder.as_deref() == Some(&me);
    let op = if keys.just_pressed(KeyCode::KeyT) {
        if mine && !cam.pocket { CamOp::Pocket } else { CamOp::Take }
    } else if keys.just_pressed(KeyCode::KeyC) {
        if mine { CamOp::Place { at: None } } else { CamOp::Take }
    } else if keys.just_pressed(KeyCode::KeyR) {
        if matches!(cam.film, Phase::Idle) { CamOp::Start { countdown: None } } else { CamOp::Stop }
    } else if keys.just_pressed(KeyCode::Space) {
        CamOp::Photo
    } else if keys.just_pressed(KeyCode::KeyX) {
        CamOp::Lens { front: None }
    } else if keys.just_pressed(KeyCode::KeyG) {
        // оба → по одному → снова оба
        let mut names: Vec<String> = actors.iter().map(|a| a.0.clone()).collect();
        names.sort();
        let i = match &cam.aim {
            Aim::Actor(a) => names.iter().position(|n| n == a).map(|i| i + 1).unwrap_or(0),
            _ => 0,
        };
        CamOp::Aim { target: names.get(i).cloned().unwrap_or_else(|| "both".into()) }
    } else if keys.just_pressed(KeyCode::KeyM) {
        CamOp::Mode { mode: cam.mode.next() }
    } else if keys.just_pressed(KeyCode::KeyZ) {
        CamOp::Size { size: cam.size.next() }
    } else if keys.just_pressed(KeyCode::KeyH) {
        cam.app = if cam.app == PhoneApp::Home { PhoneApp::Camera } else { PhoneApp::Home };
        return;
    } else {
        return;
    };
    // Взять, поставить, убрать — действие героя (может пойти), остальное сразу.
    let who = match op {
        CamOp::Take | CamOp::Place { .. } | CamOp::Pocket => me,
        _ => "camera".into(),
    };
    if let Err(e) = crate::live::command(&mut live, &mut player, &who, Action::Camcorder { op }) {
        let t = time.elapsed_secs_f64();
        cam.now(e, t, 5.0);
    }
}

/// P — телефон в углу окна: обычный, крупный, спрятать.
pub fn resize(keys: Res<ButtonInput<KeyCode>>, mut cam: ResMut<Camcorder>, mut q: Query<&mut Node, With<Screen>>) {
    if keys.just_pressed(KeyCode::KeyP) {
        cam.finder = (cam.finder + 1) % 3;
        let k = if cam.finder == 2 { 1.8 } else { 1.0 };
        for mut n in &mut q {
            (n.width, n.height) = (Val::Px(SCREEN.0 * k), Val::Px(SCREEN.1 * k));
        }
    }
}

/// Строка состояния и телефон в углу.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn show(
    cam: Res<Camcorder>,
    live: Res<Live>,
    time: Res<Time<Real>>,
    mut hud: Query<(&mut Text, &mut BackgroundColor), (With<Hud>, Without<Shutter>)>,
    mut frame: Query<(&mut Visibility, &mut BorderColor), (With<Frame>, Without<HomeScreen>)>,
    mut home: Query<&mut Visibility, (With<HomeScreen>, Without<Frame>)>,
    mut status: Query<&mut Text, (With<Status>, Without<Hud>)>,
    mut shutter: Query<&mut BackgroundColor, (With<Shutter>, Without<Hud>, Without<Flash>)>,
    mut flash: Query<&mut BackgroundColor, (With<Flash>, Without<Hud>, Without<Shutter>)>,
) {
    let now = time.elapsed_secs_f64();
    let bars = {
        let n = (sound::loudness(cam.mic_level) * 8.0).round() as usize;
        format!("{}{}", "▮".repeat(n), "▯".repeat(8 - n))
    };
    let mic = match cam.mic() {
        Some(Mic::Off) | None => "микрофон выключен".to_string(),
        Some(_) => format!("микрофон включён {bars}"),
    };
    let who = match &cam.aim {
        Aim::Both => "оба".to_string(),
        Aim::Actor(a) if *a == live.player => "ты".into(),
        Aim::Actor(a) => a.clone(),
        Aim::Point(_) => "место".into(),
    };
    let mine = cam.holder.as_deref() == Some(&live.player);
    let c = if !mine {
        "T — взять телефон"
    } else if cam.pocket {
        "T — достать телефон"
    } else {
        "T — убрать · C — на штатив"
    };
    let lens = if cam.front { "фронтальная" } else { "основная" };
    let setup = format!(
        "{c} · X — камера {lens} · G — кого: {who}\nM — {} · Z — план {} · P — размер · H — домой",
        cam.mode.russian(),
        cam.size.russian()
    );
    let mut s = match &cam.film {
        Phase::Idle => format!("ТЕЛЕФОН · R — видео · Пробел — фото\n{setup}"),
        Phase::Countdown { left, mic: m, .. } if m.ready() => {
            format!("Начинаю через {} · {mic} · R — отмена\n{setup}", left.ceil().max(1.0))
        }
        Phase::Countdown { .. } => {
            "Жду микрофон: если macOS спрашивает разрешение, нажми «Разрешить» · R — отмена".to_string()
        }
        Phase::Rolling(r) => {
            let t = (now - r.t0) as u32;
            format!("● ЗАПИСЬ {}:{:02} · {mic} · R — стоп\n{setup}", t / 60, t % 60)
        }
        Phase::Saving(_) => "Собираю ролик, микрофон выключен…".to_string(),
    };
    let open_for = match &cam.film {
        Phase::Countdown { open_for, .. } => *open_for,
        Phase::Rolling(r) => (now - r.t0) as f32 + 2.0,
        _ => 0.0,
    };
    if let Some(t) = cam.mic().and_then(|m| m.trouble(open_for)) {
        s.push_str(&format!("\n{t}"));
    }
    if !cam.hint.is_empty() {
        s.push_str(&format!("\nПОДСКАЗКА: {}", cam.hint));
    }
    if now < cam.note.1 {
        s.push_str(&format!("\n{}", cam.note.0));
    }
    let on_air = cam.mic().is_some();
    for (mut t, mut bg) in &mut hud {
        if t.0 != s {
            t.0 = s.clone();
        }
        bg.set_if_neq(BackgroundColor(if on_air {
            Color::srgba(0.62, 0.06, 0.08, 0.85)
        } else {
            Color::srgba(0.05, 0.06, 0.1, 0.6)
        }));
    }

    let shown = cam.finder > 0 && !cam.pocket;
    for (mut v, mut b) in &mut frame {
        v.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        let c = if on_air { Color::srgb(0.95, 0.15, 0.15) } else { Color::srgb(0.93, 0.52, 0.20) };
        b.set_if_neq(BorderColor::all(c));
    }
    for mut v in &mut home {
        v.set_if_neq(if cam.app == PhoneApp::Home { Visibility::Inherited } else { Visibility::Hidden });
    }
    let line = match &cam.film {
        Phase::Rolling(r) => {
            let t = (now - r.t0) as u32;
            format!("● {}:{:02}", t / 60, t % 60)
        }
        Phase::Countdown { left, .. } => format!("{}", left.ceil().max(1.0)),
        Phase::Saving(_) => "сохраняю…".into(),
        Phase::Idle if cam.front => "фронтальная".into(),
        Phase::Idle => "основная".into(),
    };
    for mut t in &mut status {
        if t.0 != line {
            t.0 = line.clone();
        }
    }
    for mut bg in &mut shutter {
        bg.set_if_neq(BackgroundColor(if matches!(cam.film, Phase::Rolling(_)) {
            Color::srgb(0.92, 0.12, 0.12)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.35)
        }));
    }
    // Вспышка на экране: фото сделано.
    let k = (1.0 - (now - cam.flashed) / 0.35).clamp(0.0, 1.0) as f32;
    for mut bg in &mut flash {
        bg.set_if_neq(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, k * 0.9)));
    }
}

/// Субтитр к репликам Claude в самом ролике.
pub fn subtitle(
    cam: Res<Camcorder>,
    time: Res<Time<Real>>,
    ui_scale: Res<UiScale>,
    mut boxes: Query<&mut Visibility, With<SubtitleBox>>,
    mut text: Query<(&mut Text, &mut TextFont, &mut Node), With<SubtitleText>>,
) {
    let now = time.elapsed_secs_f64();
    let line = cam.playing.last().and_then(|p| {
        let k = ((now - p.since) / p.clip.seconds().max(0.01) as f64) as f32;
        p.subtitles.iter().find(|s| (s.from..s.to).contains(&k)).map(|s| s.text.clone())
    });
    for mut v in &mut boxes {
        v.set_if_neq(if line.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Масштаб интерфейса общий и зависит от окна, а кадр ролика — нет.
    let px = |x: f32| x * cam.size_px.x as f32 / 1080.0 / ui_scale.0.max(1e-3);
    for (mut t, mut f, mut n) in &mut text {
        if let Some(l) = &line {
            if t.0 != *l {
                t.0 = l.clone();
            }
        }
        let size = bevy::text::FontSize::Px(px(50.0));
        if f.font_size != size {
            f.font_size = size;
            n.padding = UiRect::axes(Val::Px(px(30.0)), Val::Px(px(16.0)));
            n.border_radius = BorderRadius::all(Val::Px(px(24.0)));
        }
    }
}
