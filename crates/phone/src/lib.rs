//! Телефон внутри мира: предмет, который снимает вертикальные ролики с двумя
//! голосами — человека из микрофона и Claude из программы озвучки — и фото.
//! Его держат в руке, ставят на штатив, убирают в карман.
//!
//! - `lib.rs` — сам предмет: кто держит, куда смотрит, запись и фото;
//! - `rules.rs` — команды [`CamOp`], кадрирование, субтитры, без Bevy;
//! - `model.rs` — как он выглядит в мире; `ui.rs` — кнопки и экран в окне;
//! - `film.rs` — кадры и сборка MP4; `sound.rs` — микрофон, динамики,
//!   сведение; `voice.rs` — голос Claude; `script.rs` — готовые реплики;
//! - `tools.rs` — те же команды для MCP-сервера.
//!
//! О мире телефон знает мало: снимает персонажей ([`Walker`]) с меткой
//! [`OnCamera`] и ждёт [`WorldReady`]. Им он пишет в [`Acting`]: громкость
//! речи и поднятую с телефоном руку.
//!
//! Снимает вторая камера Bevy в текстуру: окно человека остаётся его
//! собственным видом, служебных надписей в ролике нет. Часы одни —
//! `Time<Real>`: по ним от начала записи ставятся на место кадры, голос из
//! микрофона и реплики Claude. Файлы остаются на компьютере человека
//! (`out/clips`, `out/photos`), никуда не отправляются.

pub mod film;
pub mod model;
pub mod rules;
pub mod script;
pub mod sound;
pub mod tools;
pub mod ui;
pub mod voice;

use avian3d::prelude::*;
use bevy::app::AppExit;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::Real;
use home_walk::figure::{Acting, OWN_BODY};
use home_walk::player::{EYE, FLOAT};
use home_walk::{Layer, Walker};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use film::{Film, FPS};
pub use rules::{CamMode, CamOp, ShotSize};
use rules::{PauseGate, Subtitle};
use sound::{Clip, Mic, Speaker, VoiceDetector};

/// Высота объектива на штативе.
const TRIPOD: f32 = 1.3;
/// Отсчёт перед записью по умолчанию.
const COUNTDOWN: f32 = 3.0;
/// Насколько картинка отстаёт от звука, с.
const PICTURE_LAG: f64 = 0.02;
/// Самый длинный ролик: чтобы забытая запись не заняла диск.
const LIMIT: f64 = 600.0;
/// Дальше этого герой не в кадре «оба», м.
const NEAR: f32 = 12.0;
/// Дотянуться до телефона на штативе, м.
const REACH: f32 = 1.8;

/// Голова стоящего над землёй, м. У сидящего она там, где глаза места.
const HEAD: f32 = 1.47;

/// Кого снимает телефон: метка на персонаже.
#[derive(Component, Debug, Clone)]
pub struct OnCamera {
    pub name: String,
    /// Им управляет человек за этим компьютером.
    pub human: bool,
}

/// Мир загружен, можно снимать.
#[derive(Resource, Default)]
pub struct WorldReady(pub bool);

/// Человек рядом с телефоном. Издали видоискатель спрятан и не рисует свой
/// кадр: это вторая картинка мира, и видеокарте она не бесплатная.
#[derive(Resource)]
pub struct Near(pub bool);

impl Default for Near {
    fn default() -> Self {
        Self(true)
    }
}

/// Клавиши сейчас нужны другому: `Q` в облёте, `T` у руля.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    #[default]
    All,
    /// Только видео (`R`).
    Few,
}

/// Надписи и телефон в углу спрятаны. Пока идёт запись, они видны всё равно:
/// человек должен знать, что микрофон включён.
#[derive(Resource, Default)]
pub struct Quiet(pub bool);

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
    /// Шрифт с кириллицей.
    pub font: String,
    /// Где телефон стоит в начале; высоту земли находит сам.
    pub spot: Vec3,
    /// Готовые реплики Claude: см. [`script`].
    pub script: Option<PathBuf>,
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

/// Кадр: где объектив, куда смотрит и угол по вертикали, градусы.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
}

/// Очередь разговора.
#[derive(Debug, Clone)]
pub enum Cue {
    /// Подсказка человеку в окне: что сказать.
    Hint(String),
    Say(Line),
}

/// Реплика. `after_pause` — подождать, пока человек договорит.
#[derive(Debug, Clone)]
pub struct Line {
    pub actor: String,
    pub text: String,
    pub clip: Option<Arc<Clip>>,
    pub after_pause: bool,
    /// Сколько держать субтитр, если голоса нет.
    pub seconds: Option<f32>,
}

struct Playing {
    line: Line,
    seconds: f64,
    since: f64,
    subtitles: Vec<Subtitle>,
}

/// Кто где в этом кадре.
#[derive(Debug, Clone)]
struct Seen {
    entity: Entity,
    name: String,
    human: bool,
    head: Vec3,
    /// Куда смотрит, и то же по земле.
    gaze: Vec3,
    dir: Vec3,
}

#[derive(Resource)]
pub struct Camcorder {
    cast: Vec<Seen>,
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
    /// Рука относительно головы того, кто держит.
    hand: Vec3,
    /// Поставить камеру сразу, без плавного перехода.
    snap: bool,
    /// Кадр ставит режиссёр (сценарий), а не штатив и не рука.
    staged: Option<Frame>,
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
    queue: VecDeque<Cue>,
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
    human_voice: bool,
    mic_level: f32,
    camera: Entity,
    image: Handle<Image>,
    size_px: UVec2,
}

impl Camcorder {
    fn now(&mut self, text: impl Into<String>, t: f64, seconds: f64) {
        self.note = (text.into(), t + seconds);
    }

    /// Команда: `who` — чьими руками.
    pub fn push(&mut self, who: impl Into<String>, op: CamOp) {
        self.inbox.push((who.into(), op));
    }

    /// Реплика или подсказка в очередь разговора.
    pub fn cue(&mut self, cue: Cue) {
        self.queue.push_back(cue);
    }

    /// Прислать текущий кадр.
    pub fn picture(&mut self, reply: Sender<Result<Value, String>>) {
        self.photos.push(reply);
    }

    fn human(&self) -> Option<&str> {
        self.cast.iter().find(|s| s.human).map(|s| s.name.as_str())
    }

    fn who(&self, name: &str) -> Option<&Seen> {
        self.cast.iter().find(|s| s.name == name)
    }

    fn mic(&self) -> Option<&Mic> {
        match &self.film {
            Phase::Countdown { mic, .. } => Some(mic),
            Phase::Rolling(r) => Some(&r.mic),
            _ => None,
        }
    }

    /// Что видит камера сейчас.
    pub fn frame(&self) -> Frame {
        Frame { eye: self.eye, look: self.look, fov: self.fov }
    }

    /// Поставить кадр самому; `None` — телефон снова снимает как умеет.
    pub fn stage(&mut self, frame: Option<Frame>) {
        self.staged = frame;
    }

    pub fn phase(&self) -> &'static str {
        match &self.film {
            Phase::Idle => "idle",
            Phase::Countdown { .. } => "countdown",
            Phase::Rolling(_) => "recording",
            Phase::Saving(_) => "saving",
        }
    }

    /// Что не получилось в последний раз.
    pub fn trouble(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Последний готовый ролик.
    pub fn clip(&self) -> Option<PathBuf> {
        self.done.as_ref().map(|d| d.path.clone())
    }

    /// Ждёт ли `who` своей реплики или уже говорит.
    pub fn speaks(&self, who: &str) -> bool {
        self.playing.iter().any(|p| p.line.actor == who) || self.queue.iter().any(|c| matches!(c, Cue::Say(l) if l.actor == who))
    }

    /// Где телефон сейчас.
    pub fn place(&self) -> Vec3 {
        self.eye
    }

    /// Кто сейчас говорит на записи: ему стоит смотреть в объектив. Когда кадр
    /// ставит сценарий, герои говорят друг с другом.
    pub fn on_air(&self) -> Option<&str> {
        (matches!(self.film, Phase::Rolling(_)) && self.staged.is_none()).then(|| self.playing.first().map(|p| p.line.actor.as_str())).flatten()
    }

    /// Состояние для MCP.
    pub fn status(&self) -> Value {
        let r = |v: Vec3| json!([round(v.x), round(v.y), round(v.z)]);
        let phase = self.phase();
        let seconds = match &self.film {
            Phase::Countdown { left, .. } => Some(*left as f64),
            Phase::Rolling(k) => Some(k.next as f64 / FPS as f64),
            _ => None,
        };
        json!({
            "phase": phase,
            "seconds": seconds.map(|s| (s * 10.0).round() / 10.0),
            "microphone_on": self.mic().is_some_and(|m| !matches!(m, Mic::Off)),
            "microphone": self.mic().map(Mic::name),
            "human_is_speaking": self.human_voice,
            "lines_waiting": self.queue.iter().filter(|c| matches!(c, Cue::Say(_))).count(),
            "speaking_now": self.playing.first().map(|p| p.line.actor.clone()),
            "characters": self.cast.iter().map(|s| json!({"name": s.name, "human": s.human, "head": r(s.head)})).collect::<Vec<_>>(),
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

fn t3(v: Vec3) -> rules::V3 {
    (v.x, v.y, v.z)
}

fn v3(v: rules::V3) -> Vec3 {
    Vec3::new(v.0, v.1, v.2)
}

pub struct PhonePlugin(pub Options);

/// Всё, что телефон делает за кадр.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PhoneSet;

impl Plugin for PhonePlugin {
    fn build(&self, app: &mut App) {
        if self.0.steps {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(
                1.0 / FPS as f64,
            )));
        }
        app.insert_resource(self.0.clone())
            .insert_resource(script::Lines::load(self.0.script.as_deref()))
            .init_resource::<WorldReady>()
            .init_resource::<Near>()
            .init_resource::<Keys>()
            .init_resource::<Quiet>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    (look_around, find_ground, ui::keyboard, ui::tap, ui::resize, tools::inbox).chain(),
                    (operate, listen, speak, roll, aim_camera, raise_hand, shoot, keep_photos).chain(),
                    (model::show, ui::show, ui::subtitle).chain(),
                )
                    .chain()
                    .in_set(PhoneSet),
            )
            .add_systems(Last, finish_on_exit);
    }
}

/// Камера ролика. Вид (свет, цвет, дымку) ей даёт приложение, как и окну.
#[derive(Component)]
pub struct ClipCamera;

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    options: Res<Options>,
    server: Res<AssetServer>,
) {
    // 9:16, чётные стороны (так требует видео).
    let w = options.width.clamp(270, 1080) / 2 * 2;
    let size_px = UVec2::new(w, (w * 16 / 9) / 2 * 2);
    let image = images.add(Image::new_target_texture(size_px.x, size_px.y, TextureFormat::Rgba8UnormSrgb, None));
    let eye = options.spot + Vec3::Y * TRIPOD;
    let camera = commands
        .spawn((
            Name::new("камера телефона"),
            ClipCamera,
            Camera3d::default(),
            Camera { order: -10, ..default() },
            RenderTarget::Image(ImageRenderTarget::from(image.clone())),
            Projection::from(PerspectiveProjection { near: 0.05, ..default() }),
            RenderLayers::from_layers(&[0, OWN_BODY]),
            Transform::from_translation(eye),
        ))
        .id();
    model::spawn(&mut commands, &mut meshes, &mut materials, image.clone(), eye);
    ui::spawn(&mut commands, server.load(options.font.clone()), image.clone(), camera);

    commands.insert_resource(Camcorder {
        cast: vec![],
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
        hand: Vec3::ZERO,
        snap: true,
        staged: None,
        film: Phase::Idle,
        note: (String::new(), 0.0),
        error: None,
        hint: String::new(),
        finder: 1,
        done: None,
        last_frame: -1.0,
        inbox: vec![],
        queue: VecDeque::new(),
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
        camera,
        image,
        size_px,
    });
}

/// Кто где стоит в этом кадре.
fn look_around(mut cam: ResMut<Camcorder>, actors: Query<(Entity, &OnCamera, &Walker, &Transform)>) {
    cam.cast.clear();
    for (entity, a, w, t) in &actors {
        let up = if w.seat.is_some() { EYE } else { HEAD - FLOAT };
        cam.cast.push(Seen {
            entity,
            name: a.name.clone(),
            human: a.human,
            head: t.translation + Vec3::Y * up,
            gaze: Quat::from_euler(EulerRot::YXZ, w.yaw, w.pitch, 0.0) * Vec3::NEG_Z,
            dir: Quat::from_rotation_y(w.yaw) * Vec3::NEG_Z,
        });
    }
    cam.cast.sort_by(|a, b| b.human.cmp(&a.human).then(a.name.cmp(&b.name)));
    // Герой ушёл из мира вместе с телефоном: телефон остаётся на месте.
    if cam.holder.as_ref().is_some_and(|h| cam.who(h).is_none()) {
        cam.holder = None;
        cam.pocket = false;
    }
}

const SOLID: [Layer; 2] = [Layer::World, Layer::House];

/// Земля под точкой.
fn ground(space: &SpatialQuery, from: Vec3) -> Option<f32> {
    let hit = space.cast_ray(from, Dir3::NEG_Y, 6.0, true, &SpatialQueryFilter::from_mask(SOLID))?;
    Some(from.y - hit.distance)
}

/// Штатив встаёт на землю, как только она появилась.
fn find_ground(mut cam: ResMut<Camcorder>, ready: Res<WorldReady>, options: Res<Options>, space: SpatialQuery, mut done: Local<bool>) {
    if *done || !ready.0 {
        return;
    }
    *done = true;
    if cam.holder.is_none()
        && let Some(y) = ground(&space, options.spot + Vec3::Y * 2.5)
    {
        cam.eye = options.spot.with_y(y + TRIPOD);
        cam.snap = true;
    }
}

/// Выполнить пришедшие команды.
fn operate(mut cam: ResMut<Camcorder>, options: Res<Options>, time: Res<Time<Real>>, space: SpatialQuery) {
    let now = time.elapsed_secs_f64();
    for (who, op) in std::mem::take(&mut cam.inbox) {
        cam.error = None;
        let mine = cam.holder.as_ref() == Some(&who);
        let res: Result<(), String> = match op {
            CamOp::Take => match (&cam.holder, cam.who(&who)) {
                (Some(h), _) if *h != who => Err(format!("телефон в руках у {h}")),
                (_, None) => Err(format!("нет героя «{who}»")),
                (None, Some(s)) if (s.head - cam.eye).with_y(0.0).length() > REACH => {
                    Err("телефон далеко: подойди к штативу".into())
                }
                (_, Some(s)) => {
                    cam.hand = cam.eye - s.head;
                    if cam.pocket {
                        cam.snap = true;
                    }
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
                if !mine {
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
                    Err("сначала достань телефон".into())
                } else {
                    cam.app = PhoneApp::Camera;
                    cam.shoot_photo = true;
                    Ok(())
                }
            }
            CamOp::Place => match cam.who(&who).filter(|_| mine) {
                None => Err("сначала возьми телефон".into()),
                Some(s) => {
                    let (dir, head) = (s.dir, s.head);
                    let filter = SpatialQueryFilter::from_mask(SOLID);
                    // Не за стену: до неё останется ладонь.
                    let free = Dir3::new(dir)
                        .ok()
                        .and_then(|d| space.cast_ray(head, d, 0.85, true, &filter))
                        .map_or(0.65, |h| (h.distance - 0.2).max(0.0));
                    let at = head + dir * free;
                    let y = ground(&space, at).unwrap_or(head.y - 1.6);
                    cam.eye = at.with_y(y + TRIPOD);
                    cam.holder = None;
                    cam.pocket = false;
                    cam.snap = true;
                    Ok(())
                }
            },
            CamOp::Aim { target } => {
                let xyz: Vec<_> = target.split(',').map(|s| s.trim().parse::<f32>()).collect();
                if target == "both" || target == "all" {
                    cam.aim = Aim::Both;
                    Ok(())
                } else if cam.who(&target).is_some() {
                    cam.aim = Aim::Actor(target);
                    Ok(())
                } else if let [Ok(x), Ok(y), Ok(z)] = xyz[..] {
                    cam.aim = Aim::Point(Vec3::new(x, y, z));
                    Ok(())
                } else {
                    let names: Vec<_> = cam.cast.iter().map(|s| s.name.as_str()).collect();
                    Err(format!("нет героя «{target}». Есть: both, {}", names.join(", ")))
                }
            }
            CamOp::Mode { mode } => {
                cam.mode = mode;
                Ok(())
            }
            CamOp::Size { size } => {
                cam.size = size;
                Ok(())
            }
            CamOp::Jump { eye } => {
                cam.eye = v3(eye);
                cam.holder = None;
                cam.pocket = false;
                cam.snap = true;
                if cam.mode == CamMode::Fly {
                    cam.mode = CamMode::Track;
                }
                Ok(())
            }
            CamOp::Hint { text } => {
                cam.hint = text;
                Ok(())
            }
            CamOp::Start { countdown } => {
                if !matches!(cam.film, Phase::Idle) {
                    Err("запись уже идёт".into())
                } else if cam.pocket {
                    Err("сначала достань телефон".into())
                } else if !film::ffmpeg_installed() {
                    Err("нет ffmpeg: поставь его командой brew install ffmpeg".into())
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
                cam.queue.clear();
                cam.hint.clear();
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
            warn!("телефон: {e}");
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
fn listen(mut cam: ResMut<Camcorder>, time: Res<Time<Real>>, mut voices: Query<(&OnCamera, &mut Acting)>) {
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
    let target = if voice { 0.35 + 0.65 * sound::loudness(level) } else { 0.0 };
    // за героя говорит сценарий — губы ведёт реплика
    let read = cam.human().is_some_and(|h| cam.playing.iter().any(|p| p.line.actor == h));
    for (_, mut w) in voices.iter_mut().filter(|v| v.0.human && !read) {
        let next = w.voice + (target - w.voice) * (dt * if voice { 9.0 } else { 4.0 }).min(1.0);
        w.voice = if next < 0.01 { 0.0 } else { next };
    }
}

/// Реплики Claude: дождаться паузы, начать вовремя, двигать рот.
fn speak(mut cam: ResMut<Camcorder>, options: Res<Options>, time: Res<Time<Real>>, mut voices: Query<(&OnCamera, &mut Acting)>) {
    let (now, dt) = (time.elapsed_secs_f64(), time.delta_secs());
    cam.playing.retain(|p| now - p.since < p.seconds);
    let (voice, talks) = (cam.human_voice, !cam.playing.is_empty());
    let recording = matches!(cam.film, Phase::Rolling(_));
    if recording && !talks {
        cam.gate.step(voice, dt);
    }
    while let Some(Cue::Hint(_)) = cam.queue.front().filter(|_| !talks) {
        if let Some(Cue::Hint(h)) = cam.queue.pop_front() {
            cam.hint = h;
        }
    }
    let ready = match cam.queue.front() {
        // Микрофон выключен — ждать некого.
        Some(Cue::Say(l)) => !talks && (!l.after_pause || cam.gate.open() || !recording) && !matches!(cam.film, Phase::Countdown { .. }),
        _ => false,
    };
    if ready && let Some(Cue::Say(line)) = cam.queue.pop_front() {
        cam.gate = PauseGate::default();
        cam.hint.clear();
        if let Some(clip) = &line.clip {
            if !options.steps
                && let Err(e) = cam.speaker.play(clip.clone())
            {
                cam.now(e, now, 5.0);
            }
            if let Phase::Rolling(r) = &mut cam.film {
                // Рот и субтитр появляются в кадре чуть позже звука (измерено
                // по готовому ролику) — звук ставим на столько же позже.
                r.lines.push((now - r.t0 + PICTURE_LAG, clip.clone()));
            }
        }
        // Без голоса субтитр висит, пока его читают.
        let read = line.seconds.map_or(1.0 + line.text.chars().count() as f64 * 0.06, f64::from);
        let seconds = line.clip.as_ref().map_or(read, |c| c.seconds() as f64);
        let subtitles = rules::subtitles(&line.text, 44);
        cam.playing.push(Playing { line, seconds, since: now, subtitles });
    }
    for (who, mut v) in voices.iter_mut().filter(|v| !v.0.human || cam.playing.iter().any(|p| p.line.actor == v.0.name)) {
        let level = cam.playing.iter().find(|p| p.line.actor == who.name).map_or(0.0, |p| {
            let t = (now - p.since + PICTURE_LAG) as f32;
            p.line.clip.as_ref().map_or(0.4 + 0.3 * (t * 11.0).sin(), |c| c.level_at(t))
        });
        v.voice = level;
    }
}

/// Отсчёт, начало записи и готовый файл.
#[allow(clippy::too_many_arguments)]
fn roll(
    mut cam: ResMut<Camcorder>,
    options: Res<Options>,
    time: Res<Time<Real>>,
    ready: Res<WorldReady>,
    lines: Res<script::Lines>,
) {
    let (now, dt) = (time.elapsed_secs_f64(), time.delta_secs());
    match std::mem::replace(&mut cam.film, Phase::Idle) {
        Phase::Countdown { left, open_for, mic } => {
            let open_for = open_for + dt;
            // Ждём звук: на первом запуске macOS спрашивает разрешение.
            let left = if ready.0 && mic.ready() { left - dt } else { left };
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
                    cam.queue.extend(lines.cue());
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
fn aim_camera(
    mut cam: ResMut<Camcorder>,
    time: Res<Time<Real>>,
    space: SpatialQuery,
    mut clip: Query<(&mut Transform, &mut Projection, Option<&mut bevy::post_process::dof::DepthOfField>), With<ClipCamera>>,
) {
    let dt = time.delta_secs().min(0.1);
    let snap = cam.snap;
    let ease = |speed: f32| if snap { 1.0 } else { 1.0 - (-dt * speed).exp() };
    let aspect = cam.size_px.x as f32 / cam.size_px.y as f32;
    let holder = cam.holder.as_ref().and_then(|h| cam.who(h)).cloned();
    let eye = cam.eye;
    // Кто в кадре: сам себя с вытянутой руки основная камера не снимает.
    let heads: Vec<Vec3> = cam
        .cast
        .iter()
        .filter(|s| holder.as_ref().is_none_or(|h| h.name != s.name))
        .filter(|s| match &cam.aim {
            Aim::Both => s.head.distance(eye) < NEAR,
            Aim::Actor(n) => s.name == *n,
            Aim::Point(_) => false,
        })
        .map(|s| s.head)
        .chain(if let Aim::Point(p) = cam.aim { Some(p) } else { None })
        .collect();

    // В руке. Основная камера: перед грудью, снимает туда, куда смотрит
    // герой. Фронталка: на вытянутой руке, снимает его самого.
    let mut view = None;
    let mut framing = None;
    if let Some(h) = &holder {
        let flat = h.dir;
        let right = Vec3::new(-flat.z, 0.0, flat.x);
        let hand = if cam.front { flat * 0.66 + right * 0.24 + Vec3::Y * 0.05 } else { flat * 0.58 + right * 0.2 - Vec3::Y * 0.1 };
        cam.hand = cam.hand.lerp(hand, ease(10.0));
        cam.eye = h.head + cam.hand;
        if cam.front {
            let others: Vec<_> = match &cam.aim {
                Aim::Actor(n) if *n == h.name => vec![],
                _ => cam.cast.iter().filter(|o| o.name != h.name).map(|o| t3(o.head)).collect(),
            };
            framing = rules::selfie(t3(cam.eye), t3(h.head), &others, cam.size, aspect);
        } else if h.human || heads.is_empty() {
            view = Some(h.gaze);
        }
    } else if cam.mode == CamMode::Fly && cam.staged.is_none() {
        let subject = match &cam.aim {
            Aim::Actor(n) => cam.who(n),
            _ => cam.cast.first(),
        };
        if let Some(s) = subject.cloned() {
            let filter = SpatialQueryFilter::from_mask([Layer::World, Layer::House, Layer::Door]);
            let free = |d: rules::V3, max: f32| {
                let Ok(d) = Dir3::new(v3(d)) else { return max };
                space.cast_ray(s.head, d, max + 0.2, true, &filter).map_or(max, |h| h.distance - 0.2)
            };
            let p = v3(rules::fly_eye(t3(s.head), (s.dir.x, s.dir.z), cam.size, free));
            cam.eye = cam.eye.lerp(p, ease(1.8));
        }
    }

    if let Some(f) = cam.staged {
        (cam.eye, cam.look, cam.fov) = (f.eye, f.look, f.fov);
    } else if let Some(dir) = view {
        let fov = match cam.size {
            ShotSize::Close => 28.0,
            ShotSize::Medium => 48.0,
            ShotSize::Wide => 68.0,
        };
        cam.look = cam.eye + dir * 4.0;
        cam.fov += (fov - cam.fov) * ease(6.0);
    } else {
        let speed = if framing.is_some() { 8.0 } else { 3.0 };
        if framing.is_none() && (cam.mode != CamMode::Still || snap || holder.is_some()) {
            let heads: Vec<_> = heads.into_iter().map(t3).collect();
            framing = rules::frame(t3(cam.eye), &heads, cam.size, aspect);
        }
        if let Some(f) = framing {
            let k = ease(speed);
            cam.look = cam.look.lerp(v3(f.target), k);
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

/// Рука с телефоном поднимается и опускается плавно.
fn raise_hand(cam: Res<Camcorder>, time: Res<Time<Real>>, mut hands: Query<&mut Acting>) {
    let k = (time.delta_secs() * 7.0).min(1.0);
    for s in &cam.cast {
        let Ok(mut h) = hands.get_mut(s.entity) else { continue };
        let holds = cam.holder.as_ref() == Some(&s.name) && !cam.pocket;
        let up = h.phone + (holds as i32 as f32 - h.phone) * k;
        h.phone = if up < 0.01 { 0.0 } else { up };
        if holds {
            h.selfie = cam.front;
        }
    }
}

/// Снять кадр, если подошло его время.
fn shoot(
    mut commands: Commands,
    mut cam: ResMut<Camcorder>,
    time: Res<Time<Real>>,
    (options, near): (Res<Options>, Res<Near>),
    mut cameras: Query<&mut Camera, With<ClipCamera>>,
    mut window: Query<&mut Camera, (With<IsDefaultUiCamera>, Without<ClipCamera>)>,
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
        let wanted = (!cam.pocket && near.0) || matches!(cam.film, Phase::Countdown { .. });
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
