//! Телефон внутри мира (живой режим): предмет, который снимает вертикальные
//! ролики с двумя голосами — человека из микрофона и Claude из программы
//! озвучки — и фото. Его держат в руке, ставят на штатив, убирают в карман.
//!
//! - `mod.rs` — сам предмет: кто держит, куда смотрит, запись и фото;
//! - `phone.rs` — как он выглядит в мире; `ui.rs` — кнопки и экран в окне;
//! - `film.rs` — кадры и сборка MP4; `sound.rs` — микрофон, динамики,
//!   сведение; `voice.rs` — голос Claude.
//!
//! Команды (`CamOp`) приходят из режиссёра, поэтому клавиатура, MCP и Rhai
//! делают одно и то же. Снимает вторая камера Bevy в текстуру: окно человека
//! остаётся его собственным видом, служебных надписей в ролике нет.
//!
//! Часы одни — `Time<Real>`: от начала записи по ним ставятся на место
//! кадры, голос из микрофона и реплики Claude. Файлы остаются на компьютере
//! человека (`out/clips`, `out/photos`), никуда не отправляются.

pub mod film;
pub mod phone;
pub mod sound;
pub mod ui;
pub mod voice;

use bevy::app::AppExit;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::Real;
use scene_core::camcorder::{self, CamMode, CamOp, PauseGate, ShotSize, Subtitle};
use scene_core::director::CAMERA_POINT;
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
/// Отсчёт перед записью по умолчанию.
const COUNTDOWN: f32 = 3.0;
/// Насколько картинка отстаёт от звука, с.
const PICTURE_LAG: f64 = 0.02;
/// Самый длинный ролик: чтобы забытая запись не заняла диск.
const LIMIT: f64 = 600.0;

/// Что открыто на телефоне. Новое приложение — новый вариант.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneApp {
    Home,
    Camera,
}

/// Настройки запуска.
#[derive(Resource, Clone)]
pub struct Options {
    /// Папка готовых роликов.
    pub out: PathBuf,
    /// Папка фото.
    pub photos: PathBuf,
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
    /// Убран в карман (того, кто держит).
    pocket: bool,
    app: PhoneApp,
    /// Снимает фронтальная камера.
    front: bool,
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
    /// Кому показать текущий кадр (Claude смотрит через MCP).
    photos: Vec<Sender<Result<Value, String>>>,
    /// Сохранить следующий кадр как фото.
    shoot_photo: bool,
    saved: Arc<Mutex<Vec<Result<PathBuf, String>>>>,
    last_photo: Option<PathBuf>,
    flashed: f64,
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

/// Кто держит телефон в поднятой руке: вес позы 0..1 и фронталка ли.
#[derive(Resource, Default)]
pub struct Holding(pub HashMap<String, (f32, bool)>);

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
            "in_pocket": self.pocket,
            "lens": if self.front { "front" } else { "back" },
            "last_photo": self.last_photo.as_ref().map(|p| p.display().to_string()),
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
            .init_resource::<Holding>()
            .add_systems(Startup, setup.after(crate::scene::setup))
            .add_systems(
                Update,
                (ui::keyboard, ui::tap, ui::resize)
                    .run_if(not(crate::live::ui_keyboard))
                    .after(crate::live::LiveSet)
                    .before(crate::player::tick),
            )
            .add_systems(
                Update,
                (
                    operate,
                    listen,
                    speak,
                    roll,
                    aim_camera,
                    (face_the_shot, raise_hand),
                    shoot,
                    keep_photos,
                    phone::show,
                    ui::show,
                    ui::subtitle,
                    phone::move_mouth,
                )
                    .chain()
                    .after(crate::scene::camera_rig),
            )
            .add_systems(Last, finish_on_exit);
    }
}

#[derive(Component)]
struct ClipCamera;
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

    phone::spawn(&mut commands, &mut meshes, &mut materials, image.clone(), eye);
    for (a, _, _, children, rigged, skin) in &actors {
        if rigged || skin || a.0 == live.player {
            continue;
        }
        for body in children.iter().filter(|c| bodies.contains(*c)) {
            phone::add_mouth(&mut commands, &mut meshes, &mut materials, body, &a.0);
        }
    }
    ui::spawn(&mut commands, &assets, image.clone(), camera);

    commands.insert_resource(Camcorder {
        holder: None,
        pocket: false,
        app: PhoneApp::Camera,
        front: false,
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
        shoot_photo: false,
        saved: Arc::default(),
        last_photo: None,
        flashed: -1.0,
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

type Heads<'w, 's> = Query<
    'w,
    's,
    (&'static Actor, &'static Transform, &'static Stance, Has<Rigged>),
    (Without<ClipCamera>, Without<phone::Phone>, Without<phone::Tripod>, Without<CameraRig>),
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
                Some(h) if *h != who => Err(format!("телефон в руках у {h}")),
                _ => {
                    cam.holder = Some(who);
                    cam.pocket = false;
                    cam.app = PhoneApp::Camera;
                    if cam.mode == CamMode::Fly {
                        cam.mode = CamMode::Track;
                    }
                    Ok(())
                }
            },
            CamOp::Pocket => {
                if cam.holder.as_deref() != Some(&who) {
                    Err("телефон не в руках".into())
                } else if !matches!(cam.film, Phase::Idle | Phase::Saving(_)) {
                    Err("идёт запись: сначала стоп".into())
                } else {
                    cam.pocket = true;
                    Ok(())
                }
            }
            CamOp::Lens { front } => {
                cam.front = front.unwrap_or(!cam.front);
                cam.app = PhoneApp::Camera;
                // В руке кадр сразу другой, на штативе тот же, а телефон
                // поворачивается к героям экраном.
                cam.snap = cam.holder.is_some();
                Ok(())
            }
            CamOp::Photo => {
                if cam.pocket {
                    Err("сначала достаньте телефон".into())
                } else {
                    cam.app = PhoneApp::Camera;
                    cam.shoot_photo = true;
                    Ok(())
                }
            }
            CamOp::Place { .. } => {
                if cam.holder.as_deref() != Some(&who) {
                    Err("сначала возьмите телефон".into())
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
                    cam.pocket = false;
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
                    cam.pocket = false;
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
                } else if cam.pocket {
                    Err("сначала достаньте телефон".into())
                } else if !film::ffmpeg_installed() {
                    Err("нет ffmpeg: поставьте его командой brew install ffmpeg".into())
                } else {
                    Mic::open(&options.mic).map(|mic| {
                        info!("микрофон включён: {}", mic.name());
                        cam.detector = VoiceDetector::default();
                        cam.app = PhoneApp::Camera;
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

    // В руке. Основная камера: перед грудью, снимает туда, куда смотрит
    // герой. Фронталка: на вытянутой руке, снимает его самого.
    let mut handheld = None;
    let mut selfie = None;
    if let Some((a, t, st, rigged)) = holder.as_ref().and_then(|h| actors.iter().find(|a| a.0 .0 == *h)) {
        let dir = Vec3::new(st.yaw.sin(), 0.0, st.yaw.cos());
        // В сторону руки, которая держит телефон.
        let right = Vec3::new(-dir.z, 0.0, dir.x);
        let face = head(t, rigged);
        if cam.front {
            let want = face + dir * 0.62 + right * 0.26 + Vec3::Y * 0.04;
            cam.eye = cam.eye.lerp(want, ease(10.0, snap));
            let others: Vec<_> = match &cam.aim {
                Aim::Actor(n) if *n == a.0 => vec![],
                _ => actors.iter().filter(|o| o.0 .0 != a.0).map(|o| t3(head(o.1, o.3))).collect(),
            };
            let aspect = cam.size_px.x as f32 / cam.size_px.y as f32;
            selfie = camcorder::selfie(t3(cam.eye), t3(face), &others, cam.size, aspect);
        } else {
            let mut view = dir;
            if a.0 == live.player {
                // Человек снимает туда, куда смотрит его окно.
                if let Ok(rig) = rigs.get(assets.camera) {
                    view = -rig.dir.normalize_or(-dir);
                    view = Vec3::new(view.x, (view.y + 0.3).min(0.6), view.z).normalize_or(view);
                }
                handheld = Some(view);
            }
            let flat = Vec3::new(view.x, 0.0, view.z).normalize_or(Vec3::Z);
            let want = face + flat * 0.66 + Vec3::new(-flat.z, 0.0, flat.x) * 0.24 - Vec3::Y * 0.12;
            cam.eye = cam.eye.lerp(want, ease(10.0, snap));
            if handheld.is_none() && heads.is_empty() {
                handheld = Some(view);
            }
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

    if let Some(f) = selfie {
        let k = ease(8.0, snap);
        cam.look = cam.look.lerp(Vec3::new(f.target.0, f.target.1, f.target.2), k);
        cam.fov += (f.fov - cam.fov) * k;
    } else if let Some(dir) = handheld {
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
        let keep = cam.take_photo(now, &options);
        commands.spawn(Screenshot::image(cam.image.clone())).observe(move |c: On<ScreenshotCaptured>| {
            flying.fetch_sub(1, Ordering::SeqCst);
            for reply in &photos {
                let _ = reply.send(jpeg(&c.image));
            }
            if let Some(k) = &keep {
                k.save(&c.image);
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
        let wanted = !cam.pocket || matches!(cam.film, Phase::Countdown { .. });
        active = wanted && now - cam.last_frame >= gap;
    }

    if (!cam.photos.is_empty() || cam.shoot_photo) && !matches!(cam.film, Phase::Rolling(_)) {
        active = true;
        let photos = std::mem::take(&mut cam.photos);
        let keep = cam.take_photo(now, &options);
        commands.spawn(Screenshot::image(cam.image.clone())).observe(move |c: On<ScreenshotCaptured>| {
            for reply in &photos {
                let _ = reply.send(jpeg(&c.image));
            }
            if let Some(k) = &keep {
                k.save(&c.image);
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

/// Куда сохранить снимок.
struct KeepPhoto {
    path: PathBuf,
    saved: Arc<Mutex<Vec<Result<PathBuf, String>>>>,
}

impl KeepPhoto {
    /// JPEG в полном размере, в своём потоке.
    fn save(&self, img: &Image) {
        let (img, path, saved) = (img.clone(), self.path.clone(), self.saved.clone());
        std::thread::spawn(move || {
            let write = || -> Result<(), String> {
                let rgb = img.try_into_dynamic().map_err(|e| e.to_string())?.into_rgb8();
                let mut out = std::io::Cursor::new(Vec::new());
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
                    .encode_image(&rgb)
                    .map_err(|e| e.to_string())?;
                std::fs::write(&path, out.into_inner()).map_err(|e| format!("{}: {e}", path.display()))
            };
            let r = write();
            saved.lock().unwrap().push(r.map(|_| path));
        });
    }
}

impl Camcorder {
    fn take_photo(&mut self, now: f64, options: &Options) -> Option<KeepPhoto> {
        if !std::mem::take(&mut self.shoot_photo) {
            return None;
        }
        self.flashed = now;
        if let Err(e) = std::fs::create_dir_all(&options.photos) {
            self.now(format!("{}: {e}", options.photos.display()), now, 8.0);
            return None;
        }
        // Два снимка за секунду не должны затереть друг друга.
        let name = format!("photo_{}", stamp());
        let path = (0..)
            .map(|k| if k == 0 { format!("{name}.jpg") } else { format!("{name}_{k}.jpg") })
            .map(|n| options.photos.join(n))
            .find(|p| !p.exists() && self.last_photo.as_ref() != Some(p))?;
        Some(KeepPhoto { path, saved: self.saved.clone() })
    }
}

/// Готовые фото: сказать человеку и запомнить для MCP.
fn keep_photos(mut cam: ResMut<Camcorder>, time: Res<Time<Real>>) {
    let done = std::mem::take(&mut *cam.saved.lock().unwrap());
    for r in done {
        let now = time.elapsed_secs_f64();
        match r {
            Ok(p) => {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                info!("фото: {}", p.display());
                cam.now(format!("Фото: {name}"), now, 6.0);
                cam.last_photo = Some(p);
            }
            Err(e) => cam.now(e, now, 8.0),
        }
    }
}

/// Человек снимает туда, куда смотрит его окно, поэтому и герой
/// поворачивается туда же, а не держит телефон у себя за спиной.
fn face_the_shot(
    cam: Res<Camcorder>,
    live: Res<Live>,
    assets: Res<SceneAssets>,
    rigs: Query<&CameraRig>,
    mut actors: Query<(&Actor, &mut Stance)>,
) {
    if cam.front || cam.pocket || cam.holder.as_deref() != Some(&live.player) {
        return;
    }
    let Ok(rig) = rigs.get(assets.camera) else { return };
    for (a, mut st) in &mut actors {
        if a.0 == live.player && st.seat.is_none() {
            st.yaw = (-rig.dir.x).atan2(-rig.dir.z);
        }
    }
}

/// Рука с телефоном поднимается и опускается плавно.
fn raise_hand(cam: Res<Camcorder>, time: Res<Time<Real>>, mut holding: ResMut<Holding>) {
    let k = (time.delta_secs() * 7.0).min(1.0);
    let up = cam.holder.as_ref().filter(|_| !cam.pocket);
    if let Some(h) = up {
        holding.0.entry(h.clone()).or_insert((0.0, cam.front)).1 = cam.front;
    }
    for (name, (w, _)) in holding.0.iter_mut() {
        let to = if Some(name) == up { 1.0 } else { 0.0 };
        *w += (to - *w) * k;
    }
    holding.0.retain(|name, (w, _)| *w > 0.01 || Some(name) == up);
}

/// Кадр для Claude: небольшой JPEG в base64.
fn jpeg(img: &Image) -> Result<Value, String> {
    use base64::Engine;
    let img = img.clone().try_into_dynamic().map_err(|e| e.to_string())?;
    let small = img.resize(540, 960, image::imageops::FilterType::Triangle).into_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
        .encode_image(&small)
        .map_err(|e| e.to_string())?;
    Ok(json!({"_image_jpeg": base64::engine::general_purpose::STANDARD.encode(out.into_inner())}))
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
