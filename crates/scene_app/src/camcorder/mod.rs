//! Камера внутри мира (живой режим): штатив, который берут, ставят и
//! наводят, а он пишет вертикальный ролик с двумя голосами — человека из
//! микрофона и Claude из программы озвучки.
//!
//! Команды (`CamOp`) приходят из режиссёра, поэтому клавиатура, MCP и Rhai
//! делают одно и то же. Снимает вторая камера Bevy в текстуру: окно человека
//! остаётся его собственным видом, служебных надписей в ролике нет.
//!
//! Часы одни — `Time<Real>`: от начала записи по ним ставятся на место
//! кадры, голос из микрофона и реплики Claude.

pub mod film;
pub mod sound;
pub mod voice;

use bevy::app::AppExit;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::Real;
use scene_core::camcorder::{self, CamMode, CamOp, PauseGate, ShotSize, Subtitle};
use scene_core::director::CAMERA_POINT;
use scene_core::Action;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::humanoid::{Rigged, Stance};
use crate::live::Live;
use crate::player::Player;
use crate::scene::{Actor, CameraRig, SceneAssets, SceneSpec};
use film::{Film, FPS};
use sound::{Clip, Mic, Speaker, VoiceDetector};

/// Высота объектива на штативе.
const TRIPOD: f32 = 1.35;
/// Голова над точкой актёра-человечка.
const HEAD: f32 = 1.35;
/// Размер видоискателя в углу окна.
const FINDER: (f32, f32) = (180.0, 320.0);
/// Отсчёт перед записью по умолчанию.
const COUNTDOWN: f32 = 3.0;
/// Насколько картинка отстаёт от звука, с.
const PICTURE_LAG: f64 = 0.02;
/// Самый длинный ролик: чтобы забытая запись не заняла диск.
const LIMIT: f64 = 600.0;

/// Настройки запуска.
#[derive(Resource, Clone)]
pub struct Options {
    /// Папка готовых роликов.
    pub out: PathBuf,
    /// Микрофон: см. `Mic::open`.
    pub mic: String,
    /// Claude звучит из динамиков, наушников нет.
    pub speakers: bool,
    /// Ширина ролика: 1080 или меньше, если компьютер не успевает.
    pub width: u32,
    /// Для проверок без видеокарты: время идёт ровными шагами, один кадр
    /// окна — один кадр ролика.
    pub steps: bool,
}

/// Кого снимаем.
#[derive(Debug, Clone, PartialEq)]
enum Aim {
    Both,
    Actor(String),
    Point(Vec3),
}

/// Что с записью.
enum Phase {
    Idle,
    Countdown { left: f32, open_for: f32, mic: Mic },
    Rolling(Box<Rolling>),
    Saving(Mutex<Receiver<Result<film::Done, String>>>),
}

struct Rolling {
    film: Film,
    mic: Mic,
    /// Начало по часам Bevy и по часам компьютера.
    t0: f64,
    start: Instant,
    next: u32,
    lines: Vec<(f64, Arc<Clip>)>,
}

/// Реплика с голосом, поставленная режиссёром на своё время.
struct Cue {
    at: f32,
    actor: String,
    clip: Arc<Clip>,
    text: String,
}

struct Playing {
    actor: String,
    clip: Arc<Clip>,
    since: f64,
    subtitles: Vec<Subtitle>,
}

#[derive(Resource)]
pub struct Camcorder {
    holder: Option<String>,
    mode: CamMode,
    size: ShotSize,
    aim: Aim,
    eye: Vec3,
    look: Vec3,
    fov: f32,
    /// Поставить камеру сразу, без плавного перехода.
    snap: bool,
    film: Phase,
    /// Последнее сообщение человеку и до какой секунды его показывать.
    note: (String, f64),
    error: Option<String>,
    /// Подсказка, что сказать: только в окне.
    hint: String,
    /// Видоискатель: 0 — спрятан, 1 — в углу, 2 — крупно.
    finder: u8,
    done: Option<film::Done>,
    last_frame: f64,
    inbox: Vec<(String, CamOp)>,
    cues: Vec<Cue>,
    playing: Vec<Playing>,
    photos: Vec<Sender<Result<Value, String>>>,
    in_flight: Arc<AtomicU32>,
    speaker: Speaker,
    detector: VoiceDetector,
    /// Договорил ли человек после прошлой реплики Claude.
    gate: PauseGate,
    /// Слышно ли человека и насколько громко.
    pub human_voice: bool,
    mic_level: f32,
    last_time: f32,
    camera: Entity,
    image: Handle<Image>,
    size_px: UVec2,
}

/// Насколько громко сейчас говорит актёр (0..1): рот, жесты, прыжки.
#[derive(Resource, Default)]
pub struct Speaking(pub HashMap<String, f32>);

/// Реплика ждёт, пока человек договорит.
pub struct Waiting {
    pub actor: String,
    pub text: String,
    pub clip: Option<Arc<Clip>>,
}

impl Camcorder {
    fn now(&mut self, text: impl Into<String>, t: f64, seconds: f64) {
        self.note = (text.into(), t + seconds);
    }

    pub fn push(&mut self, actor: String, op: CamOp) {
        self.inbox.push((actor, op));
    }

    pub fn cue(&mut self, at: f32, actor: &str, text: &str, clip: Arc<Clip>) {
        self.cues.push(Cue { at, actor: actor.into(), clip, text: text.into() });
    }

    pub fn photo(&mut self, reply: Sender<Result<Value, String>>) {
        self.photos.push(reply);
    }

    fn mic(&self) -> Option<&Mic> {
        match &self.film {
            Phase::Countdown { mic, .. } => Some(mic),
            Phase::Rolling(r) => Some(&r.mic),
            _ => None,
        }
    }

    /// Для `get_state` и `rec_status`.
    pub fn status(&self) -> Value {
        let r = |v: Vec3| json!([round(v.x), round(v.y), round(v.z)]);
        let (phase, seconds) = match &self.film {
            Phase::Idle => ("idle", None),
            Phase::Countdown { left, .. } => ("countdown", Some(*left as f64)),
            Phase::Rolling(k) => ("recording", Some(k.next as f64 / FPS as f64)),
            Phase::Saving(_) => ("saving", None),
        };
        json!({
            "phase": phase,
            "seconds": seconds.map(|s| (s * 10.0).round() / 10.0),
            "microphone_on": self.mic().is_some_and(|m| !matches!(m, Mic::Off)),
            "microphone": self.mic().map(Mic::name),
            "human_is_speaking": self.human_voice,
            "held_by": self.holder,
            "position": r(self.eye),
            "looking_at": r(self.look),
            "aim": match &self.aim {
                Aim::Both => json!("both"),
                Aim::Actor(a) => json!(a),
                Aim::Point(p) => r(*p),
            },
            "mode": CamMode::NAMES[self.mode as usize],
            "size": ShotSize::NAMES[self.size as usize],
            "error": self.error,
            "last_clip": self.done.as_ref().map(|d| json!({
                "path": d.path.display().to_string(),
                "seconds": (d.seconds * 10.0).round() / 10.0,
                "frames": d.stats.written,
                "repeated_frames": d.stats.repeated,
                "human_voice_heard": !d.mic_silent,
            })),
        })
    }
}

fn round(x: f32) -> f64 {
    (x as f64 * 100.0).round() / 100.0
}

pub struct CamcorderPlugin(pub Options);

impl Plugin for CamcorderPlugin {
    fn build(&self, app: &mut App) {
        if self.0.steps {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(
                1.0 / FPS as f64,
            )));
        }
        app.insert_resource(self.0.clone())
            .init_resource::<Speaking>()
            .add_systems(Startup, setup.after(crate::scene::setup))
            .add_systems(
                Update,
                keyboard
                    .run_if(not(crate::live::ui_keyboard))
                    .after(crate::live::LiveSet)
                    .before(crate::player::tick),
            )
            .add_systems(
                Update,
                (operate, listen, speak, roll, aim_camera, shoot, show_prop, show_hud, show_subtitle, move_mouth)
                    .chain()
                    .after(crate::scene::camera_rig),
            )
            .add_systems(Update, size_finder.run_if(not(crate::live::ui_keyboard)))
            .add_systems(Last, finish_on_exit);
    }
}

#[derive(Component)]
struct ClipCamera;
#[derive(Component)]
struct Prop;
#[derive(Component)]
struct Legs;
#[derive(Component)]
struct Tally(Handle<StandardMaterial>);
#[derive(Component)]
struct Finder;
#[derive(Component)]
struct FinderFrame;
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct SubtitleText;
#[derive(Component)]
struct SubtitleBox;
#[derive(Component)]
struct Mouth(String);

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut live: ResMut<Live>,
    options: Res<Options>,
    assets: Res<SceneAssets>,
    spec: Res<SceneSpec>,
    actors: Query<(&Actor, &Transform, &Stance, &Children, Has<Rigged>, Has<crate::humanoid::PendingSkin>)>,
    bodies: Query<(), With<crate::alive::Body>>,
) {
    // 9:16, чётные стороны (так требует видео).
    let w = options.width.clamp(270, 1080) / 2 * 2;
    let size_px = UVec2::new(w, (w * 16 / 9) / 2 * 2);
    let image = images.add(Image::new_target_texture(size_px.x, size_px.y, TextureFormat::Rgba8UnormSrgb, None));

    // Где стоит в начале: в разметке карты или перед человеком.
    let nav = live.director.nav.clone();
    let spot = nav.points.get(CAMERA_POINT).copied().unwrap_or_else(|| {
        let (p, yaw) = actors
            .iter()
            .find(|a| a.0 .0 == live.player)
            .map(|(_, t, s, ..)| (t.translation, s.yaw))
            .unwrap_or_default();
        let want = (p.x + yaw.sin() * 3.6, p.z + yaw.cos() * 3.6);
        if nav.walk_circles.is_empty() && nav.walk_rects.is_empty() {
            want
        } else {
            nav.nearest_free(want, 0.35).unwrap_or(want)
        }
    });
    live.director.nav.points.insert(CAMERA_POINT.into(), spot);
    let eye = Vec3::new(spot.0, nav.floor(spot) + TRIPOD, spot.1);

    // Камера ролика: те же свет и цвет, что у окна.
    let camera = commands
        .spawn((
            ClipCamera,
            Camera3d::default(),
            Camera {
                order: -10,
                is_active: true,
                clear_color: ClearColorConfig::Custom(crate::scene::srgb(spec.def.background)),
                ..default()
            },
            RenderTarget::Image(ImageRenderTarget::from(image.clone())),
            Projection::Perspective(PerspectiveProjection::default()),
            Transform::from_translation(eye),
        ))
        .id();
    crate::look::apply_to_camera(&mut commands, camera, &spec.def.look, spec.def.background);

    // Штатив с камерой. Объектив чуть позади точки съёмки, поэтому сама
    // камера в свой кадр не попадает.
    let mut mat = |c: (f32, f32, f32)| {
        materials.add(StandardMaterial { base_color: Color::srgb(c.0, c.1, c.2), perceptual_roughness: 0.6, ..default() })
    };
    let (dark, metal, tally) = (mat((0.09, 0.1, 0.13)), mat((0.55, 0.57, 0.62)), mat((0.25, 0.05, 0.05)));
    let part = |commands: &mut Commands, parent, mesh: Handle<Mesh>, m: &Handle<StandardMaterial>, t: Transform| {
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), t, ChildOf(parent))).id()
    };
    let prop = commands.spawn((Prop, Transform::from_translation(eye), Visibility::default())).id();
    let body = meshes.add(Cuboid::new(0.16, 0.15, 0.24));
    part(&mut commands, prop, body, &dark, Transform::from_xyz(0.0, 0.0, 0.3));
    let lens = meshes.add(Cylinder::new(0.055, 0.12));
    let forward = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    part(&mut commands, prop, lens, &metal, Transform::from_xyz(0.0, 0.0, 0.13).with_rotation(forward));
    let lamp = meshes.add(Sphere::new(0.028));
    let lamp = part(&mut commands, prop, lamp, &tally, Transform::from_xyz(0.05, 0.1, 0.2));
    commands.entity(lamp).insert(Tally(tally.clone()));
    // Ноги не наклоняются вместе с камерой, поэтому отдельно.
    let legs = commands.spawn((Legs, Transform::from_translation(eye), Visibility::default())).id();
    let leg = meshes.add(Cylinder::new(0.014, 1.36));
    for k in 0..3 {
        let a = std::f32::consts::TAU * k as f32 / 3.0;
        let tilt = Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.2);
        let mid = Vec3::Y * -0.08 + tilt * Vec3::new(0.0, -0.66, 0.0);
        part(&mut commands, legs, leg.clone(), &dark, Transform::from_translation(mid).with_rotation(tilt));
    }

    // Рот тем, у кого тело без скелета (куб): открывается по громкости.
    let mouth_mesh = meshes.add(Sphere::new(0.5));
    let mouth_mat = mat((0.05, 0.09, 0.12));
    for (a, _, _, children, rigged, skin) in &actors {
        if rigged || skin || a.0 == live.player {
            continue;
        }
        for body in children.iter().filter(|c| bodies.contains(*c)) {
            commands.spawn((
                Mouth(a.0.clone()),
                Mesh3d(mouth_mesh.clone()),
                MeshMaterial3d(mouth_mat.clone()),
                Transform::from_xyz(0.0, -0.08, 0.25).with_scale(Vec3::new(0.11, 0.012, 0.02)),
                ChildOf(body),
            ));
        }
    }

    // Окно: видоискатель справа вверху и строка состояния.
    commands
        .spawn((
            FinderFrame,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                top: Val::Px(12.0),
                border: UiRect::all(Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BorderColor::all(Color::srgb(0.9, 0.9, 0.95)),
            BackgroundColor(Color::BLACK),
        ))
        .with_children(|p| {
            p.spawn((Finder, ImageNode::new(image.clone()), Node { width: Val::Px(FINDER.0), height: Val::Px(FINDER.1), ..default() }));
        });
    commands.spawn((
        Hud,
        Text::new(""),
        TextFont::from(assets.font.clone()).with_font_size(16.0),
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
            UiTargetCamera(camera),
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

    commands.insert_resource(Camcorder {
        holder: None,
        mode: CamMode::default(),
        size: ShotSize::default(),
        aim: Aim::Both,
        eye,
        look: eye + Vec3::NEG_Z,
        fov: 45.0,
        snap: true,
        film: Phase::Idle,
        note: (String::new(), 0.0),
        error: None,
        hint: String::new(),
        finder: 1,
        done: None,
        last_frame: -1.0,
        inbox: vec![],
        cues: vec![],
        playing: vec![],
        photos: vec![],
        in_flight: Arc::default(),
        speaker: Speaker::default(),
        detector: VoiceDetector::default(),
        gate: PauseGate::default(),
        human_voice: false,
        mic_level: 0.0,
        last_time: 0.0,
        camera,
        image,
        size_px,
    });
}

/// C — взять или поставить, R — запись, G — кого снимать, M — как камера
/// двигается, Z — крупность.
fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    cam: Res<Camcorder>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    actors: Query<&Actor>,
    time: Res<Time<Real>>,
    mut commands: Commands,
) {
    let me = live.player.clone();
    let op = if keys.just_pressed(KeyCode::KeyC) {
        if cam.holder.as_deref() == Some(&me) { CamOp::Place { at: None } } else { CamOp::Take }
    } else if keys.just_pressed(KeyCode::KeyR) {
        if matches!(cam.film, Phase::Idle) { CamOp::Start { countdown: None } } else { CamOp::Stop }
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
    } else {
        return;
    };
    // Взять и поставить — действие героя (может пойти), остальное — сразу.
    let who = if matches!(op, CamOp::Take | CamOp::Place { .. }) { me } else { "camera".into() };
    if let Err(e) = crate::live::command(&mut live, &mut player, &who, Action::Camcorder { op }) {
        let t = time.elapsed_secs_f64();
        commands.queue(move |w: &mut World| w.resource_mut::<Camcorder>().now(e, t, 5.0));
    }
}

type Heads<'w, 's> = Query<
    'w,
    's,
    (&'static Actor, &'static Transform, &'static Stance, Has<Rigged>),
    (Without<ClipCamera>, Without<Prop>, Without<Legs>, Without<CameraRig>),
>;

fn head(t: &Transform, rigged: bool) -> Vec3 {
    t.translation + if rigged { Vec3::Y * HEAD } else { Vec3::ZERO }
}

/// Выполнить пришедшие команды.
#[allow(clippy::too_many_arguments)]
fn operate(
    mut cam: ResMut<Camcorder>,
    mut live: ResMut<Live>,
    options: Res<Options>,
    spec: Res<SceneSpec>,
    time: Res<Time<Real>>,
    actors: Heads,
    rigs: Query<&CameraRig>,
    assets: Res<SceneAssets>,
) {
    let now = time.elapsed_secs_f64();
    for (who, op) in std::mem::take(&mut cam.inbox) {
        cam.error = None;
        let res: Result<(), String> = match op {
            CamOp::Take => match &cam.holder {
                Some(h) if *h != who => Err(format!("камера в руках у {h}")),
                _ => {
                    cam.holder = Some(who);
                    Ok(())
                }
            },
            CamOp::Place { .. } => {
                if cam.holder.as_deref() != Some(&who) {
                    Err("сначала возьмите камеру".into())
                } else if let Some((_, t, st, _)) = actors.iter().find(|a| a.0 .0 == who) {
                    // Человек ставит туда, куда смотрит, остальные — перед собой.
                    let mut dir = Vec3::new(st.yaw.sin(), 0.0, st.yaw.cos());
                    if who == live.player {
                        if let Ok(rig) = rigs.get(assets.camera) {
                            dir = Vec3::new(-rig.dir.x, 0.0, -rig.dir.z).normalize_or(dir);
                        }
                    }
                    let nav = &mut live.director.nav;
                    let p = t.translation;
                    let mut spot = (p.x + dir.x * 0.55, p.z + dir.z * 0.55);
                    if !(nav.walk_circles.is_empty() && nav.walk_rects.is_empty()) && !nav.free(spot, 0.1) {
                        spot = (p.x, p.z);
                    }
                    nav.points.insert(CAMERA_POINT.into(), spot);
                    cam.eye = Vec3::new(spot.0, nav.floor(spot) + TRIPOD, spot.1);
                    cam.holder = None;
                    cam.snap = true;
                    Ok(())
                } else {
                    Err(format!("нет актёра «{who}»"))
                }
            }
            CamOp::Aim { target } => {
                let point = |x: f32, y: f32, z: f32| Aim::Point(Vec3::new(x, y, z));
                let xyz: Vec<_> = target.split(',').map(|s| s.trim().parse::<f32>()).collect();
                let aim = if target == "both" || target == "all" {
                    Ok(Aim::Both)
                } else if actors.iter().any(|a| a.0 .0 == target) {
                    Ok(Aim::Actor(target))
                } else if let [Ok(x), Ok(y), Ok(z)] = xyz[..] {
                    Ok(point(x, y, z))
                } else {
                    let nav = &live.director.nav;
                    live.director.resolve(&target).map(|p| point(p.0, nav.floor(p) + 1.0, p.1))
                };
                aim.map(|a| cam.aim = a)
            }
            CamOp::Mode { mode } => {
                cam.mode = mode;
                Ok(())
            }
            CamOp::Size { size } => {
                cam.size = size;
                Ok(())
            }
            CamOp::View { name } => match spec.def.views.get(&name) {
                Some(v) => {
                    let c = v.get(scene_core::Format::Vertical);
                    let target = crate::scene::v3(c.target);
                    cam.eye = target + crate::scene::v3(c.direction).normalize() * c.distance;
                    cam.look = target;
                    cam.fov = c.fov.unwrap_or(45.0);
                    cam.aim = Aim::Point(target);
                    cam.mode = CamMode::Still;
                    cam.holder = None;
                    cam.snap = false;
                    let spot = (cam.eye.x, cam.eye.z);
                    live.director.nav.points.insert(CAMERA_POINT.into(), spot);
                    Ok(())
                }
                None => Err(format!(
                    "нет точки съёмки «{name}». Есть: {}",
                    spec.def.views.keys().cloned().collect::<Vec<_>>().join(", ")
                )),
            },
            CamOp::Hint { text } => {
                cam.hint = text;
                Ok(())
            }
            CamOp::Start { countdown } => {
                if !matches!(cam.film, Phase::Idle) {
                    Err("запись уже идёт".into())
                } else if !film::ffmpeg_installed() {
                    Err("нет ffmpeg: поставьте его командой brew install ffmpeg".into())
                } else {
                    Mic::open(&options.mic).map(|mic| {
                        info!("микрофон включён: {}", mic.name());
                        cam.detector = VoiceDetector::default();
                        cam.done = None;
                        let left = countdown.unwrap_or(COUNTDOWN).clamp(0.0, 30.0);
                        cam.film = Phase::Countdown { left, open_for: 0.0, mic };
                    })
                }
            }
            CamOp::Stop => {
                // Реплики, которые ждали паузы, к новому ролику не относятся.
                live.waiting.clear();
                match std::mem::replace(&mut cam.film, Phase::Idle) {
                Phase::Rolling(r) => {
                    let seconds = now - r.t0;
                    save(&mut cam, *r, seconds, &options);
                    Ok(())
                }
                Phase::Countdown { .. } => {
                    cam.now("Запись отменена, микрофон выключен", now, 4.0);
                    Ok(())
                }
                other => {
                    cam.film = other;
                    Err("запись не идёт".into())
                }
            }
            }
        };
        if let Err(e) = res {
            warn!("камера: {e}");
            cam.now(e.clone(), now, 6.0);
            cam.error = Some(e);
        }
    }
}

/// Отдать снятое на сборку. Микрофон закрывается там же, первым делом.
fn save(cam: &mut Camcorder, r: Rolling, seconds: f64, options: &Options) {
    let stamp = r.film.tmp.file_name().and_then(|n| n.to_str()).unwrap_or("clip").replace(".tmp.mp4", ".mp4");
    let take = film::Take {
        film: r.film,
        mic: r.mic,
        start: r.start,
        seconds,
        lines: r.lines,
        speakers: options.speakers,
        out: options.out.join(stamp),
    };
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(film::develop(take));
    });
    cam.film = Phase::Saving(Mutex::new(rx));
}

/// Имя файла по местному времени: `clip_2026-12-26_00-30-12`.
fn stamp() -> String {
    std::process::Command::new("date")
        .arg("+%Y-%m-%d_%H-%M-%S")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            d.as_secs().to_string()
        })
}

/// Уровень микрофона и слышно ли человека.
fn listen(mut cam: ResMut<Camcorder>, live: Res<Live>, time: Res<Time<Real>>, mut speaking: ResMut<Speaking>) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs_f64();
    let level = match &cam.film {
        Phase::Countdown { mic, .. } => mic.level(0.0),
        Phase::Rolling(r) => r.mic.level(now - r.t0),
        _ => 0.0,
    };
    cam.mic_level = level;
    let on = cam.mic().is_some();
    let mut voice = on && cam.detector.step(level, dt);
    // Без наушников микрофон слышит и Claude: это не человек.
    voice &= cam.playing.is_empty() || !matches!(cam.mic(), Some(Mic::Device { .. })) || level > 0.03;
    cam.human_voice = voice;
    let w = speaking.0.entry(live.player.clone()).or_default();
    let target = if voice { 0.35 + 0.65 * sound::loudness(level) } else { 0.0 };
    *w += (target - *w) * (dt * if voice { 9.0 } else { 4.0 }).min(1.0);
    if !on && *w < 0.01 {
        *w = 0.0;
    }
}

/// Реплики Claude: дождаться паузы, начать вовремя, двигать рот.
#[allow(clippy::too_many_arguments)]
fn speak(
    mut cam: ResMut<Camcorder>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    mut speaking: ResMut<Speaking>,
) {
    let (now, dt) = (time.elapsed_secs_f64(), time.delta_secs());
    // Сцену вернули в начало из панели: старые реплики больше не ждём.
    if player.time + 0.5 < cam.last_time {
        cam.cues.clear();
        live.waiting.clear();
    }
    cam.last_time = player.time;

    // Первая в очереди ждёт, пока человек договорит.
    let voice = cam.human_voice;
    let claude_talks = !cam.playing.is_empty() || cam.cues.iter().any(|c| c.at <= player.time + 0.05);
    let recording = matches!(cam.film, Phase::Rolling(_));
    if recording && !claude_talks {
        cam.gate.step(voice, dt);
    }
    if !live.waiting.is_empty() && !claude_talks && !matches!(cam.film, Phase::Countdown { .. }) {
        // Микрофон выключен — ждать некого.
        if cam.gate.open() || !recording {
            cam.gate = PauseGate::default();
            let w = live.waiting.remove(0);
            if let Err(e) = crate::live::say(&mut live, &mut player, Some(&mut cam), &w.actor, w.text, None, w.clip) {
                cam.now(e, now, 5.0);
            }
        }
    }

    let due = player.time;
    let (start, later): (Vec<Cue>, Vec<Cue>) = std::mem::take(&mut cam.cues).into_iter().partition(|c| c.at <= due);
    cam.cues = later;
    for c in start {
        cam.gate = PauseGate::default();
        if !options.steps {
            if let Err(e) = cam.speaker.play(c.clip.clone()) {
                cam.now(e, now, 5.0);
            }
        }
        if let Phase::Rolling(r) = &mut cam.film {
            // Рот и субтитр появляются в кадре чуть позже звука (измерено по
            // готовому ролику) — звук ставим на столько же позже.
            r.lines.push((now - r.t0 + PICTURE_LAG, c.clip.clone()));
        }
        let subtitles = camcorder::subtitles(&c.text, 44);
        cam.playing.push(Playing { actor: c.actor, clip: c.clip, since: now, subtitles });
    }
    let human = live.player.clone();
    speaking.0.retain(|k, _| *k == human);
    cam.playing.retain(|p| now - p.since < p.clip.seconds() as f64);
    for p in &cam.playing {
        speaking.0.insert(p.actor.clone(), p.clip.level_at((now - p.since + PICTURE_LAG) as f32));
    }
}

/// Отсчёт, начало записи и готовый файл.
#[allow(clippy::too_many_arguments)]
fn roll(
    mut cam: ResMut<Camcorder>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    library: Res<crate::models::ModelLibrary>,
    server: Res<AssetServer>,
    fitting: Query<(), With<crate::models::FitTo>>,
    skins: Query<(), With<crate::humanoid::PendingSkin>>,
) {
    let (now, dt) = (time.elapsed_secs_f64(), time.delta_secs());
    match std::mem::replace(&mut cam.film, Phase::Idle) {
        Phase::Countdown { left, open_for, mic } => {
            let loaded = library.loaded(&server) && fitting.is_empty() && skins.is_empty();
            let open_for = open_for + dt;
            // Ждём звук: на первом запуске macOS спрашивает разрешение.
            let left = if loaded && mic.ready() { left - dt } else { left };
            if left > 0.0 {
                if open_for > 60.0 {
                    cam.error = Some("микрофон так и не включился".into());
                    cam.now("Микрофон так и не включился", now, 8.0);
                    return;
                }
                cam.film = Phase::Countdown { left, open_for, mic };
                return;
            }
            let made = std::fs::create_dir_all(&options.out).map_err(|e| format!("{}: {e}", options.out.display()));
            let tmp = options.out.join(format!("clip_{}.tmp.mp4", stamp()));
            let size = cam.size_px;
            match made.and_then(|_| Film::start(tmp, size.x, size.y)) {
                Ok(film) => {
                    info!("запись ролика началась");
                    cam.gate = PauseGate::default();
                    let start = time.last_update().unwrap_or_else(Instant::now);
                    cam.film = Phase::Rolling(Box::new(Rolling { film, mic, t0: now, start, next: 0, lines: vec![] }));
                }
                Err(e) => {
                    error!("{e}");
                    cam.now(e.clone(), now, 8.0);
                    cam.error = Some(e);
                }
            }
        }
        Phase::Rolling(r) if now - r.t0 > LIMIT => {
            save(&mut cam, *r, LIMIT, &options);
            cam.now("Ролик дошёл до 10 минут, записываю в файл", now, 8.0);
        }
        Phase::Saving(rx) => {
            let got = rx.lock().unwrap().try_recv();
            match got {
                Ok(Ok(done)) => {
                    let repeated = done.stats.repeated * 100 / done.stats.written.max(1);
                    info!("ролик готов: {} ({:.1} с, повторов кадров {repeated}%)", done.path.display(), done.seconds);
                    let name = done.path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                    let quiet = if done.mic_silent && options.mic != "off" { "\nТвоего голоса в ролике не слышно" } else { "" };
                    cam.now(format!("Готово: {name}{quiet}"), now, 20.0);
                    #[cfg(target_os = "macos")]
                    {
                        let _ = std::process::Command::new("open").arg("-R").arg(&done.path).spawn();
                    }
                    cam.done = Some(done);
                }
                Ok(Err(e)) => {
                    error!("ролик не собран: {e}");
                    cam.now(e.clone(), now, 20.0);
                    cam.error = Some(e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => cam.film = Phase::Saving(rx),
                Err(_) => cam.error = Some("сборка ролика прервалась".into()),
            }
        }
        other => cam.film = other,
    }
}

/// Куда смотрит камера и где она сейчас.
#[allow(clippy::too_many_arguments)]
fn aim_camera(
    mut cam: ResMut<Camcorder>,
    live: Res<Live>,
    time: Res<Time<Real>>,
    actors: Heads,
    rigs: Query<&CameraRig>,
    assets: Res<SceneAssets>,
    mut clip: Query<
        (&mut Transform, &mut Projection, Option<&mut bevy::post_process::dof::DepthOfField>),
        (With<ClipCamera>, Without<CameraRig>),
    >,
) {
    let dt = time.delta_secs().min(0.1);
    let ease = |speed: f32, snap: bool| if snap { 1.0 } else { 1.0 - (-dt * speed).exp() };
    let snap = cam.snap;
    let holder = cam.holder.clone();
    let heads: Vec<Vec3> = match &cam.aim {
        Aim::Both => actors.iter().filter(|a| Some(&a.0 .0) != holder.as_ref()).map(|a| head(a.1, a.3)).collect(),
        Aim::Actor(n) if Some(n) != holder.as_ref() => {
            actors.iter().filter(|a| a.0 .0 == *n).map(|a| head(a.1, a.3)).collect()
        }
        Aim::Actor(_) => vec![],
        Aim::Point(p) => vec![*p],
    };
    let t3 = |v: Vec3| (v.x, v.y, v.z);

    // В руках: перед лицом того, кто держит.
    let mut handheld = None;
    if let Some((a, t, st, rigged)) = holder.as_ref().and_then(|h| actors.iter().find(|a| a.0 .0 == *h)) {
        let mut dir = Vec3::new(st.yaw.sin(), 0.0, st.yaw.cos());
        if a.0 == live.player {
            // Человек снимает туда, куда смотрит его окно.
            if let Ok(rig) = rigs.get(assets.camera) {
                dir = -rig.dir.normalize_or(-dir);
                dir = Vec3::new(dir.x, (dir.y + 0.3).min(0.6), dir.z).normalize_or(dir);
            }
            handheld = Some(dir);
        }
        let flat = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z);
        let want = head(t, rigged) + flat * 0.5;
        cam.eye = cam.eye.lerp(want, ease(10.0, snap));
        if handheld.is_none() && heads.is_empty() {
            handheld = Some(dir);
        }
    } else if cam.mode == CamMode::Fly {
        let subject = match &cam.aim {
            Aim::Actor(n) => actors.iter().find(|a| a.0 .0 == *n),
            _ => actors.iter().find(|a| a.0 .0 == live.player),
        };
        if let Some((_, t, st, rigged)) = subject {
            let nav = &live.director.nav;
            let p = camcorder::fly_eye(t3(head(t, rigged)), st.yaw.to_degrees(), cam.size, nav);
            cam.eye = cam.eye.lerp(Vec3::new(p.0, p.1, p.2), ease(1.8, snap));
        }
    }

    if let Some(dir) = handheld {
        let fov = match cam.size {
            ShotSize::Close => 28.0,
            ShotSize::Medium => 48.0,
            ShotSize::Wide => 68.0,
        };
        cam.look = cam.eye + dir * 4.0;
        cam.fov += (fov - cam.fov) * ease(6.0, snap);
    } else if cam.mode != CamMode::Still || snap || holder.is_some() {
        let aspect = cam.size_px.x as f32 / cam.size_px.y as f32;
        let heads: Vec<_> = heads.into_iter().map(t3).collect();
        if let Some(f) = camcorder::frame(t3(cam.eye), &heads, cam.size, aspect) {
            let k = ease(3.0, snap);
            cam.look = cam.look.lerp(Vec3::new(f.target.0, f.target.1, f.target.2), k);
            cam.fov += (f.fov - cam.fov) * k;
        }
    }
    cam.snap = false;

    let Ok((mut t, mut proj, dof)) = clip.single_mut() else { return };
    *t = Transform::from_translation(cam.eye).looking_at(cam.look, Vec3::Y);
    if let Projection::Perspective(p) = proj.as_mut() {
        p.fov = cam.fov.to_radians();
    }
    if let Some(mut dof) = dof {
        dof.focal_distance = cam.eye.distance(cam.look).max(0.3);
    }
}

/// Снять кадр, если подошло его время.
fn shoot(
    mut commands: Commands,
    mut cam: ResMut<Camcorder>,
    time: Res<Time<Real>>,
    options: Res<Options>,
    mut cameras: Query<&mut Camera, With<ClipCamera>>,
    mut window: Query<&mut Camera, (With<CameraRig>, Without<ClipCamera>)>,
) {
    let now = time.elapsed_secs_f64();
    let Ok(mut camera) = cameras.get_mut(cam.camera) else { return };
    let mut active = false;

    let mut due = None;
    let in_flight = cam.in_flight.load(Ordering::SeqCst);
    if let Phase::Rolling(r) = &mut cam.film {
        // Чуть округляем: при ровных шагах 1/30 погрешность не съест кадр.
        let index = ((now - r.t0) * FPS as f64 + 1e-3).floor() as u32;
        // Видеокарта ещё отдаёт прошлые кадры — этот пропускаем.
        if index >= r.next && in_flight < 6 {
            r.next = index + 1;
            due = r.film.sender().map(|tx| (index, tx));
        }
    }
    if let Some((index, tx)) = due {
        active = true;
        let flying = cam.in_flight.clone();
        flying.fetch_add(1, Ordering::SeqCst);
        // Снимок текстуры в кадре один, поэтому Claude получает этот же.
        let photos = std::mem::take(&mut cam.photos);
        commands.spawn(Screenshot::image(cam.image.clone())).observe(move |c: On<ScreenshotCaptured>| {
            flying.fetch_sub(1, Ordering::SeqCst);
            for reply in &photos {
                let _ = reply.send(jpeg(&c.image, 540, 960));
            }
            match c.image.clone().try_into_dynamic() {
                Ok(img) => film::send(&tx, index, img.into_rgba8().into_raw()),
                Err(e) => warn!("кадр {index}: {e}"),
            }
        });
    } else if !matches!(cam.film, Phase::Rolling(_)) {
        // Видоискатель: пока считаем до начала — плавно, просто так — реже.
        let gap = match cam.film {
            Phase::Countdown { .. } => 0.0,
            _ => 0.08,
        };
        let wanted = cam.finder > 0 || matches!(cam.film, Phase::Countdown { .. });
        active = wanted && now - cam.last_frame >= gap;
    }

    if !cam.photos.is_empty() && !matches!(cam.film, Phase::Rolling(_)) {
        active = true;
        let photos = std::mem::take(&mut cam.photos);
        commands.spawn(Screenshot::image(cam.image.clone())).observe(move |c: On<ScreenshotCaptured>| {
            for reply in &photos {
                let _ = reply.send(jpeg(&c.image, 540, 960));
            }
        });
    }
    if active {
        cam.last_frame = now;
    }
    if options.steps {
        // Проверка без видеокарты: пока пишем, окно не рисуем — вдвое быстрее.
        let on = !matches!(cam.film, Phase::Rolling(_));
        for mut c in &mut window {
            if c.is_active != on {
                c.is_active = on;
            }
        }
    }
    if camera.is_active != active {
        camera.is_active = active;
    }
}

/// Кадр для Claude: небольшой JPEG в base64.
pub fn jpeg(img: &Image, w: u32, h: u32) -> Result<Value, String> {
    use base64::Engine;
    let img = img.clone().try_into_dynamic().map_err(|e| e.to_string())?;
    let small = img.resize(w, h, image::imageops::FilterType::Triangle).into_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
        .encode_image(&small)
        .map_err(|e| e.to_string())?;
    Ok(json!({"_image_jpeg": base64::engine::general_purpose::STANDARD.encode(out.into_inner())}))
}

fn show_prop(
    cam: Res<Camcorder>,
    mut prop: Query<&mut Transform, (With<Prop>, Without<Legs>)>,
    mut legs: Query<(&mut Transform, &mut Visibility), With<Legs>>,
    tally: Query<&Tally>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lit: Local<Option<bool>>,
) {
    let look = Transform::from_translation(cam.eye).looking_at(cam.look, Vec3::Y);
    for mut t in &mut prop {
        *t = look;
    }
    let on_tripod = cam.holder.is_none() && cam.mode != CamMode::Fly;
    for (mut t, mut v) in &mut legs {
        let back = look.rotation * Vec3::Z;
        t.translation = cam.eye + Vec3::new(back.x, 0.0, back.z).normalize_or_zero() * 0.3;
        *v = if on_tripod { Visibility::Inherited } else { Visibility::Hidden };
    }
    // Красная лампа горит, пока включён микрофон.
    let on = cam.mic().is_some();
    if *lit != Some(on) {
        *lit = Some(on);
        for t in &tally {
            if let Some(mut m) = materials.get_mut(&t.0) {
                m.emissive = if on { LinearRgba::rgb(9.0, 0.3, 0.2) } else { LinearRgba::BLACK };
            }
        }
    }
}

/// Строка состояния в окне: микрофон, запись, клавиши.
#[allow(clippy::type_complexity)]
fn show_hud(
    cam: Res<Camcorder>,
    live: Res<Live>,
    time: Res<Time<Real>>,
    mut text: Query<(&mut Text, &mut BackgroundColor), With<Hud>>,
    mut finder: Query<(&mut Visibility, &mut BorderColor), With<FinderFrame>>,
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
    let me = cam.holder.as_deref() == Some(&live.player);
    let c = if me { "C — поставить" } else { "C — взять камеру" };
    let setup = format!("{c} · G — кого: {who} · M — {} · Z — план {} · P — видоискатель", cam.mode.russian(), cam.size.russian());
    let mut s = match &cam.film {
        Phase::Idle => format!("КАМЕРА · R — запись\n{setup}"),
        Phase::Countdown { left, mic: m, .. } if m.ready() => {
            format!("Начинаю через {} · {mic} · R — отмена\n{setup}", left.ceil().max(1.0))
        }
        Phase::Countdown { .. } => "Жду микрофон: если macOS спрашивает разрешение, нажми «Разрешить» · R — отмена".to_string(),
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
    let live_mic = cam.mic().is_some();
    for (mut t, mut bg) in &mut text {
        if t.0 != s {
            t.0 = s.clone();
        }
        let want = if live_mic { Color::srgba(0.62, 0.06, 0.08, 0.85) } else { Color::srgba(0.05, 0.06, 0.1, 0.6) };
        if bg.0 != want {
            bg.0 = want;
        }
    }
    for (mut v, mut b) in &mut finder {
        *v = if cam.finder > 0 { Visibility::Inherited } else { Visibility::Hidden };
        *b = BorderColor::all(if live_mic { Color::srgb(0.95, 0.15, 0.15) } else { Color::srgb(0.9, 0.9, 0.95) });
    }
}

/// Субтитр к репликам Claude в самом ролике.
fn show_subtitle(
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
        *v = if line.is_some() { Visibility::Inherited } else { Visibility::Hidden };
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

/// P — видоискатель: в углу, крупно, спрятать.
fn size_finder(keys: Res<ButtonInput<KeyCode>>, mut cam: ResMut<Camcorder>, mut q: Query<&mut Node, With<Finder>>) {
    if keys.just_pressed(KeyCode::KeyP) {
        cam.finder = (cam.finder + 1) % 3;
        let k = if cam.finder == 2 { 2.0 } else { 1.0 };
        for mut n in &mut q {
            (n.width, n.height) = (Val::Px(FINDER.0 * k), Val::Px(FINDER.1 * k));
        }
    }
}

fn move_mouth(speaking: Res<Speaking>, mut q: Query<(&Mouth, &mut Transform)>) {
    for (m, mut t) in &mut q {
        let open = speaking.0.get(&m.0).copied().unwrap_or(0.0);
        t.scale = Vec3::new(0.11 - 0.03 * open, 0.012 + 0.1 * open, 0.02);
    }
}

/// Окно закрыли посреди записи: ролик всё равно собираем.
fn finish_on_exit(mut exit: MessageReader<AppExit>, cam: Option<ResMut<Camcorder>>, options: Res<Options>, time: Res<Time<Real>>) {
    if exit.read().next().is_none() {
        return;
    }
    let Some(mut cam) = cam else { return };
    if let Phase::Rolling(r) = std::mem::replace(&mut cam.film, Phase::Idle) {
        let seconds = time.elapsed_secs_f64() - r.t0;
        save(&mut cam, *r, seconds, &options);
    }
    if let Phase::Saving(rx) = &cam.film {
        match rx.lock().unwrap().recv() {
            Ok(Ok(d)) => println!("ролик готов: {}", d.path.display()),
            Ok(Err(e)) => eprintln!("ролик не собран: {e}"),
            Err(_) => {}
        }
    }
}
