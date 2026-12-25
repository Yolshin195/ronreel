//! Живой режим (`--play`): по карте можно гулять. Все входы — клавиатура и
//! мышь, MCP-сервер, скрипты Rhai — отдают команды одному режиссёру
//! (`scene_core::director`), а он кладёт шаги в тот же timeline, что
//! играет сценарии RON. Новое действие в ядре сразу доступно всем входам.
//!
//! Управление: WASD или стрелки — идти (Shift — бегом), мышь с зажатой
//! кнопкой — крутить камеру, колесо — ближе/дальше, E или щелчок — сесть на
//! ближайшее место или встать, 1–9 — точки съёмки сцены, F — камера снова
//! за спиной. Tab — панель сценариев, V — 16:9 или 9:16, F11 — полный экран
//! (см. editor.rs).

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use scene_core::director::Director;
use scene_core::nav::RADIUS;
use scene_core::Action;
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use crate::camcorder::{sound::Clip, Camcorder, Waiting};
use crate::humanoid::Stance;
use crate::player::Player;
use crate::scene::{Actor, CameraRig, FollowRequest, Nav, SceneAssets, SceneSpec};

/// Команда в ядро от любого входа (MCP, скрипт).
pub enum Cmd {
    /// Действие актёра (или камеры: актёр `camera`).
    Do { actor: String, action: Action },
    /// Реплика: с голосом, если его уже озвучили; `after_pause` — сказать,
    /// когда человек договорит (слышно по микрофону камеры).
    Say { actor: String, text: String, seconds: Option<f32>, clip: Option<Arc<Clip>>, after_pause: bool },
    /// Состояние сцены.
    State,
    /// Кадр видоискателя камеры (ответ приходит, когда он нарисован).
    Photo,
}

pub struct Request {
    pub cmd: Cmd,
    pub reply: Sender<Result<Value, String>>,
}

/// Канал от MCP-сервера и скриптов в игру.
#[derive(Resource)]
pub struct Inbox(pub Mutex<Receiver<Request>>);

/// Состояние живого режима.
#[derive(Resource)]
pub struct Live {
    pub director: Director,
    /// Актёр, которым управляет человек.
    pub player: String,
    /// Мышь сдвинулась с зажатой кнопкой — это поворот камеры, не щелчок.
    dragged: f32,
    pub mcp: Option<String>,
    /// Реплики, которые ждут, пока человек договорит.
    pub waiting: Vec<Waiting>,
}

impl Live {
    pub fn new(director: Director, player: String, mcp: Option<String>) -> Self {
        Self { director, player, dragged: 0.0, mcp, waiting: vec![] }
    }
}

#[derive(Component)]
pub struct LiveHud;

pub struct LivePlugin;

/// Системы живого режима (панель редактора идёт после них).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LiveSet;

impl Plugin for LivePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup.after(crate::scene::setup)).add_systems(
            Update,
            (
                sync_director,
                inbox,
                // Пока печатают в панели или мышь над ней — игра клавиши и мышь не берёт.
                keyboard.run_if(not(ui_keyboard)),
                mouse_camera.run_if(not(ui_any)),
                hud,
            )
                .chain()
                .in_set(LiveSet)
                .before(crate::player::tick),
        );
    }
}

/// Печатают в панели сценариев (если она есть).
pub fn ui_keyboard(w: Option<Res<bevy_egui::input::EguiWantsInput>>) -> bool {
    w.is_some_and(|w| w.wants_any_keyboard_input())
}

/// Панель забирает клавиатуру или мышь.
pub fn ui_any(w: Option<Res<bevy_egui::input::EguiWantsInput>>) -> bool {
    w.is_some_and(|w| w.wants_any_keyboard_input() || w.wants_any_pointer_input())
}

fn setup(mut commands: Commands, live: Res<Live>, assets: Res<SceneAssets>, mut rigs: Query<&mut CameraRig>) {
    // Камера за спиной игрока.
    if let (Some(&player), Ok(mut rig)) = (assets.actors.get(&live.player), rigs.get_mut(assets.camera)) {
        rig.follow = Some(player);
        rig.distance = 4.5;
        let d = Vec3::new(rig.dir.x, 0.35, rig.dir.z).normalize_or(Vec3::new(0.0, 0.35, 1.0));
        rig.dir = d;
    }
    commands.spawn((
        LiveHud,
        Text::new(""),
        TextFont::from(assets.font.clone()).with_font_size(15.0),
        TextColor(Color::srgb(0.95, 0.95, 0.97)),
        BackgroundColor(Color::srgba(0.05, 0.06, 0.1, 0.55)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            bottom: Val::Px(10.0),
            padding: UiRect::all(Val::Px(8.0)),
            ..default()
        },
    ));
}

/// Свободный актёр: режиссёр берёт его настоящее положение.
fn sync_director(
    mut live: ResMut<Live>,
    player: Res<Player>,
    actors: Query<(&Actor, &Transform, &Stance)>,
) {
    let now = player.time;
    for (a, t, st) in &actors {
        let p = t.translation;
        live.director.sync(&a.0, (p.x, p.y, p.z), st.yaw.to_degrees(), st.seat.clone(), now);
    }
}

/// Дать команду ядру: режиссёр раскладывает её в шаги, шаги идут в timeline.
pub fn command(live: &mut Live, player: &mut Player, actor: &str, action: Action) -> Result<Value, String> {
    let now = player.time;
    let name = action.name();
    let steps = live.director.plan(now, actor, action, true)?;
    let start = steps.first().map(|s| s.at).unwrap_or(now);
    let end = steps.iter().map(|s| s.end()).fold(start, f32::max);
    let names: Vec<&str> = steps.iter().map(|s| s.action.name()).collect();
    for s in steps {
        player.timeline.push(s);
    }
    Ok(json!({
        "ok": true,
        "actor": actor,
        "command": name,
        "steps": names,
        "starts_in": (start - now).max(0.0),
        "ends_in": (end - now).max(0.0),
    }))
}

/// Реплика актёра. С голосом она длится ровно столько, сколько звучит.
pub fn say(
    live: &mut Live,
    player: &mut Player,
    cam: Option<&mut Camcorder>,
    actor: &str,
    text: String,
    seconds: Option<f32>,
    clip: Option<Arc<Clip>>,
) -> Result<Value, String> {
    let now = player.time;
    let duration = clip.as_ref().map(|c| c.seconds()).or(seconds);
    let mut v = command(live, player, actor, Action::Say { text: text.clone(), duration })?;
    if let (Some(clip), Some(cam)) = (clip, cam) {
        let at = now + v["starts_in"].as_f64().unwrap_or(0.0) as f32;
        cam.cue(at, actor, &text, clip);
        v["voiced"] = json!(true);
    }
    Ok(v)
}

/// Команды от MCP и скриптов.
#[allow(clippy::too_many_arguments)]
fn inbox(
    inbox: Option<Res<Inbox>>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    spec: Res<SceneSpec>,
    actors: Query<(&Actor, &Transform, &Stance)>,
    rigs: Query<&CameraRig>,
    assets: Res<SceneAssets>,
    mut cam: Option<ResMut<Camcorder>>,
) {
    let Some(inbox) = inbox else { return };
    let Ok(rx) = inbox.0.lock() else { return };
    while let Ok(req) = rx.try_recv() {
        let res = match req.cmd {
            Cmd::Do { actor, action } => command(&mut live, &mut player, &actor, action),
            Cmd::Say { actor, text, clip, after_pause: true, .. } => {
                let queue = live.waiting.len() + 1;
                live.waiting.push(Waiting { actor, text, clip });
                Ok(json!({"ok": true, "waiting_for_pause": true, "place_in_queue": queue}))
            }
            Cmd::Say { actor, text, seconds, clip, .. } => {
                say(&mut live, &mut player, cam.as_deref_mut(), &actor, text, seconds, clip)
            }
            Cmd::State => {
                let mut v = state(&live, &player, &spec, &actors, &rigs, &assets);
                v["clip_camera"] = cam.as_ref().map(|c| c.status()).unwrap_or_default();
                Ok(v)
            }
            Cmd::Photo => match cam.as_mut() {
                Some(c) => {
                    c.photo(req.reply);
                    continue;
                }
                None => Err("камеры для роликов нет".into()),
            },
        };
        let _ = req.reply.send(res);
    }
}

fn state(
    live: &Live,
    player: &Player,
    spec: &SceneSpec,
    actors: &Query<(&Actor, &Transform, &Stance)>,
    rigs: &Query<&CameraRig>,
    assets: &SceneAssets,
) -> Value {
    let now = player.time;
    let nav = &live.director.nav;
    let list: Vec<Value> = actors
        .iter()
        .map(|(a, t, st)| {
            let p = t.translation;
            let mut busy = live.director.actors.get(&a.0).map(|p| (p.busy_until - now).max(0.0)).unwrap_or(0.0);
            // Реплика ждёт паузы в речи человека — актёр ещё не закончил.
            busy += live.waiting.iter().filter(|w| w.actor == a.0).count() as f32;
            json!({
                "name": a.0,
                "position": [r(p.x), r(p.y), r(p.z)],
                "yaw": r(st.yaw.to_degrees()),
                "seat": st.seat,
                "inside_rv": nav.room((p.x, p.z)).is_some(),
                "busy_for": r(busy),
                "controlled_by_human": a.0 == live.player,
            })
        })
        .collect();
    let seats: Vec<Value> = nav
        .seats
        .iter()
        .map(|(n, s)| json!({"name": n, "at": [s.at.0, s.at.1, s.at.2], "occupied_by": live.director.occupant(n)}))
        .collect();
    let points: Value = nav.points.iter().map(|(n, p)| (n.clone(), json!([p.0, p.1]))).collect::<serde_json::Map<_, _>>().into();
    let camera = rigs.get(assets.camera).ok().map(|rig| {
        let following = rig.follow.and_then(|e| assets.actors.iter().find(|(_, v)| **v == e).map(|(k, _)| k.clone()));
        json!({"following": following, "target": [r(rig.target.x), r(rig.target.y), r(rig.target.z)], "distance": r(rig.distance)})
    });
    json!({
        "time": r(now),
        "scene": spec.def.name,
        "actors": list,
        "seats": seats,
        "points": points,
        "views": spec.def.views.keys().collect::<Vec<_>>(),
        "camera": camera,
        "gestures": ["Wave", "Shrug", "Nod", "Point", "Celebrate", "Think", "PushAside", "Stretch"],
        "moods": ["Neutral", "Happy", "Sad", "Thinking", "Surprised", "Angry"],
    })
}

fn r(x: f32) -> f64 {
    (x as f64 * 100.0).round() / 100.0
}

/// Ходьба игрока клавишами, E — сесть/встать.
#[allow(clippy::too_many_arguments)]
fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    nav: Res<Nav>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    assets: Res<SceneAssets>,
    rigs: Query<&CameraRig>,
    mut actors: Query<(&mut Transform, &mut Stance), With<Actor>>,
    egui_input: Option<Res<bevy_egui::input::EguiWantsInput>>,
    // Щелчок по экрану телефона — не «сесть».
    phone: Query<(&bevy::ui::RelativeCursorPosition, &InheritedVisibility)>,
) {
    let Some(&e) = assets.actors.get(&live.player) else { return };
    let now = player.time;
    let busy = live.director.actors.get(&live.player).is_some_and(|p| p.busy_until > now);
    let Ok((mut t, mut st)) = actors.get_mut(e) else { return };
    let Ok(rig) = rigs.get(assets.camera) else { return };

    let click = buttons.just_released(MouseButton::Left) && live.dragged < 6.0 && !phone.iter().any(|(c, v)| v.get() && c.cursor_over()) && !egui_input.is_some_and(|w| w.wants_any_pointer_input());
    if keys.just_pressed(KeyCode::KeyE) || click {
        if busy {
            return;
        }
        let name = live.player.clone();
        let action = if st.seat.is_some() {
            Some(Action::Stand)
        } else {
            let here = (t.translation.x, t.translation.z);
            let free_seat = nav
                .0
                .seats
                .iter()
                .filter(|(n, _)| live.director.occupant(n).is_none())
                .map(|(n, s)| {
                    let d = ((s.stand.0 - here.0).powi(2) + (s.stand.1 - here.1).powi(2))
                        .min((s.at.0 - here.0).powi(2) + (s.at.2 - here.1).powi(2));
                    (n.clone(), d)
                })
                .filter(|(_, d)| *d < 1.8 * 1.8)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            free_seat.map(|(n, _)| Action::Sit { seat: n })
        };
        if let Some(a) = action {
            let _ = command(&mut live, &mut player, &name, a);
        }
        return;
    }
    if busy {
        return;
    }

    let mut input = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        input.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        input.y -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        input.x += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        input.x -= 1.0;
    }
    if input == Vec2::ZERO {
        return;
    }
    if st.seat.is_some() {
        // сидит — сначала встаёт (той же командой ядра)
        let name = live.player.clone();
        let _ = command(&mut live, &mut player, &name, Action::Stand);
        return;
    }
    let fwd = Vec3::new(-rig.dir.x, 0.0, -rig.dir.z).normalize_or(Vec3::NEG_Z);
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    let dir = (fwd * input.y + right * input.x).normalize_or_zero();
    let run = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let speed = if run { 3.2 } else { scene_core::director::WALK_SPEED };
    let dt = time.delta_secs().min(0.05);
    let from = (t.translation.x, t.translation.z);
    let want = (from.0 + dir.x * speed * dt, from.1 + dir.z * speed * dt);
    let empty = nav.0.walk_circles.is_empty() && nav.0.walk_rects.is_empty();
    let to = if empty { want } else { nav.0.slide(from, want, RADIUS) };
    let floor = nav.0.floor(to) + st.hover;
    t.translation.x = to.0;
    t.translation.z = to.1;
    t.translation.y += (floor - t.translation.y) * (dt * 14.0).min(1.0);
    st.yaw = dir.x.atan2(dir.z);
}

/// Мышь крутит камеру вокруг игрока, колесо — расстояние, 1–9 — точки
/// съёмки, F — снова за спиной.
#[allow(clippy::too_many_arguments)]
fn mouse_camera(
    mut commands: Commands,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    spec: Res<SceneSpec>,
    assets: Res<SceneAssets>,
    mut rigs: Query<&mut CameraRig>,
) {
    let Ok(mut rig) = rigs.get_mut(assets.camera) else { return };
    let player_entity = assets.actors.get(&live.player).copied();
    let follow_player = || player_entity;
    if buttons.just_pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Right) {
        live.dragged = 0.0;
    }
    let held = buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right);
    if held && motion.delta != Vec2::ZERO {
        live.dragged += motion.delta.length();
        if rig.follow.is_none() {
            commands.entity(assets.camera).remove::<crate::actions::ShotTween>();
            rig.follow = follow_player();
        }
        let yaw = Quat::from_rotation_y(-motion.delta.x * 0.006);
        let mut d = yaw * rig.dir;
        let right = Vec3::Y.cross(d).normalize_or_zero();
        let pitched = Quat::from_axis_angle(right, motion.delta.y * 0.004) * d;
        if (0.05..0.92).contains(&pitched.y) {
            d = pitched;
        }
        rig.dir = d.normalize();
    }
    if scroll.delta.y != 0.0 {
        rig.distance = (rig.distance * (1.0 - scroll.delta.y * 0.1)).clamp(1.2, 25.0);
    }
    if keys.just_pressed(KeyCode::KeyF) {
        commands.entity(assets.camera).insert(FollowRequest(follow_player()));
    }
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    for (i, k) in digits.iter().enumerate() {
        if keys.just_pressed(*k) {
            if let Some(view) = spec.def.views.keys().nth(i).cloned() {
                let _ = command(&mut live, &mut player, "camera", Action::Cut { view });
            }
        }
    }
}

fn hud(live: Res<Live>, spec: Res<SceneSpec>, mut q: Query<&mut Text, With<LiveHud>>) {
    let views: Vec<String> =
        spec.def.views.keys().take(9).enumerate().map(|(i, v)| format!("{}-{v}", i + 1)).collect();
    let mcp = live.mcp.as_deref().map(|u| format!("\nMCP: {u}")).unwrap_or_default();
    for mut t in &mut q {
        t.0 = format!(
            "WASD — идти (Shift — бегом) · мышь с кнопкой — камера · колесо — ближе\n\
             E или щелчок — сесть/встать · F — камера за спиной · {}\n\
             Tab — панель сценариев · V — 16:9 / 9:16 · F11 — полный экран{mcp}",
            views.join(" ")
        );
    }
}
