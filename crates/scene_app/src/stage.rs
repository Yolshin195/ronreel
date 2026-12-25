//! Сценарий и скрипт на большой карте. Формат, команды и мост тот же, что у
//! остальных сцен ([`Scenario`], [`Action`], `mcp::Bridge` и Rhai): здесь
//! только исполнение живыми персонажами. Ходить, садиться и смотреть умеет
//! [`companion::mind`], ездить — автопилот, снимать — телефон.
//!
//! `cargo run --release -- assets/scenarios/valley_evening.ron` — сыграть и
//! записать ролик. Шаги с `at: 0.0` — расстановка до начала записи: герои
//! расходятся по местам, и только потом камера пишет.

use avian3d::prelude::{Collider, ShapeCastConfig, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;
use companion::mind::{obey, Me, Mind, Order};
use companion::survey::Ways;
use companion::words::Scene;
use dusk_walk::drive::{Autopilot, Driving};
use dusk_walk::view::View;
use dusk_walk::WalkReady;
use dusk_world::road::Road;
use home_drive::Vehicle;
use home_walk::data::SeatKind;
use home_walk::figure::{Acting, Joint};
use home_walk::{Led, Player, PlayerInput, Walker};
use phone::{Camcorder, Cue, Frame, Line, PhoneSet};
use scene_core::camcorder::CamOp;
use scene_core::rig::{self, GestureKind, Joint as Bone};
use scene_core::{lerp, smoother, Action, Scenario, Step};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::live::{Cmd, Request};
use crate::scene::v3;
use crate::walk::Def;

/// Что сыграть.
pub enum Show {
    /// Сценарий RON: сам начнёт и закончит запись. Готовый файл — туда, где
    /// просили (`SCENE_VIDEO`), и тогда окно закроется.
    Scenario(Box<Scenario>, Option<PathBuf>),
    /// Скрипт Rhai: записью управляет он сам.
    Script(String),
}

pub struct StagePlugin(pub Mutex<Option<Show>>);

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        let Some(show) = self.0.lock().unwrap().take() else { return };
        let (tx, rx) = channel();
        let over = Arc::new(AtomicBool::new(false));
        let mut play = None;
        match show {
            Show::Scenario(s, video) => play = Some(Play::new(*s, video)),
            Show::Script(code) => {
                let (bridge, over) = (crate::mcp::Bridge { tx }, over.clone());
                std::thread::spawn(move || {
                    while !bridge.state().is_ok_and(|s| s["ready"] == true) {
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    let scripts = crate::script::Scripts::default();
                    let id = scripts.run(bridge, code, Duration::ZERO)["id"].as_u64().unwrap_or(0);
                    while scripts.status(id).is_some_and(|s| s["done"] != true) {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    for l in scripts.status(id).iter().flat_map(|s| s["output"].as_array().cloned()).flatten() {
                        println!("{}", l.as_str().unwrap_or(""));
                    }
                    println!("скрипт доигран");
                    over.store(true, Ordering::SeqCst);
                });
            }
        }
        app.insert_resource(Stage { inbox: Mutex::new(rx), over, play, cast: default(), shot: None, moods: false, freed: false })
            .add_systems(Update, (listen, follow_script, perform, shoot, gestures).chain().before(PhoneSet).after(companion::mind::think))
            .add_systems(PostUpdate, window.before(TransformSystems::Propagate));
    }
}

#[derive(Resource)]
struct Stage {
    inbox: Mutex<Receiver<Request>>,
    /// Скрипт закончился: герой снова ваш.
    over: Arc<AtomicBool>,
    play: Option<Play>,
    cast: BTreeMap<String, Part>,
    shot: Option<Shot>,
    moods: bool,
    freed: bool,
}

/// Дела одного героя: идут по очереди.
#[derive(Default)]
struct Part {
    queue: VecDeque<Task>,
    now: Option<Task>,
    /// До какой секунды занят тем, у чего есть длительность.
    until: f32,
    gesture: Option<(GestureKind, f32, f32)>,
}

impl Part {
    fn busy(&self) -> bool {
        self.now.is_some() || !self.queue.is_empty()
    }

    /// Держит ли ролик. Поездку до конца не ждём: она может длиться минуты.
    fn holds(&self) -> bool {
        self.now.iter().chain(&self.queue).any(|t| !matches!(t, Task::Drive(_)))
    }
}

#[derive(Clone, Debug)]
enum Task {
    /// Просьба телу; `true` — ждать, пока дойдёт.
    Body(Order, bool),
    Wheel,
    Drive(String),
    Rest(f32),
    Say(Line),
    Gesture(GestureKind, f32),
    Phone(phone::CamOp),
}

impl Task {
    /// Занимает ноги: новая такая просьба сценария отменяет прежнюю.
    fn moves(&self) -> bool {
        matches!(self, Task::Body(_, true) | Task::Wheel | Task::Drive(_)) || matches!(self, Task::Body(Order::Stand | Order::Put { .. }, _))
    }
}

/// Кадр режиссёра: цель, откуда смотрим, расстояние, угол.
type View4 = (Vec3, Vec3, f32, f32);

enum Shot {
    Move { from: View4, to: View4, start: f32, seconds: f32 },
    /// Рядом с героем, а если он за рулём — рядом с домом.
    Chase { who: String, eye: Option<Vec3> },
}

fn frame((target, dir, far, fov): View4) -> Frame {
    Frame { eye: target + dir * far, look: target, fov }
}

fn view_of(f: Frame) -> View4 {
    let d = f.eye - f.look;
    (f.look, d.normalize_or(Vec3::Z), d.length().max(0.01), f.fov)
}

/// Одни и те же герои под именами разных сцен.
fn who(name: &str) -> &str {
    match name {
        "aleksey" | "hero" | "human" => "player",
        "cube" => "claude",
        n => n,
    }
}

/// «x, z».
fn point(s: &str) -> Option<(f32, f32)> {
    let (x, z) = s.split_once(',')?;
    Some((x.trim().parse().ok()?, z.trim().parse().ok()?))
}

/// Во что превращается команда для этих героев.
fn tasks(action: Action, line: impl FnOnce(String, Option<f32>) -> Line) -> Result<Vec<Task>, String> {
    let name = action.name();
    let walk = |to: &str| match point(to) {
        Some((x, z)) => Task::Body(Order::WalkAt { x, z }, true),
        None => Task::Body(Order::WalkTo { to: who(to).into() }, true),
    };
    Ok(match action {
        Action::Say { text, duration } => vec![Task::Say(line(text, duration))],
        Action::WalkTo { to } => vec![walk(&to)],
        Action::Sit { seat } => vec![Task::Body(Order::Sit { seat }, true)],
        Action::Stand => vec![Task::Body(Order::Stand, false), Task::Rest(Action::SEAT_SECONDS)],
        Action::Drive { to } => vec![Task::Wheel, Task::Drive(to)],
        Action::LookAt { target } => vec![Task::Body(Order::LookAt { target: who(&target).into() }, false)],
        // в сценах 0° — на зрителя (+Z), 90° — вправо (+X)
        Action::Face { yaw } => vec![Task::Body(Order::Turn { yaw: yaw.to_radians() + std::f32::consts::PI }, false)],
        Action::MoveTo { x, z, duration, .. } if duration <= 0.1 => vec![Task::Body(Order::Put { x, z }, false)],
        Action::MoveTo { x, z, .. } => vec![Task::Body(Order::WalkAt { x, z }, true)],
        Action::Path { points, .. } => points.last().map(|p| Task::Body(Order::WalkAt { x: p.0, z: p.2 }, true)).into_iter().collect(),
        Action::Gesture { name, duration } => vec![Task::Gesture(name, duration.unwrap_or(name.default_duration()))],
        Action::Mood { .. } => vec![],
        Action::Camcorder { op: CamOp::Place { at: Some(at) } } => vec![walk(&at), Task::Phone(phone::CamOp::Place)],
        Action::Camcorder { op } => vec![Task::Phone(phone_op(op)?)],
        _ => return Err(format!("{name}: на большой карте этого пока нет")),
    })
}

fn phone_op(op: CamOp) -> Result<phone::CamOp, String> {
    use phone::CamOp as P;
    let same = |n: &'static str| n;
    Ok(match op {
        CamOp::Take => P::Take,
        CamOp::Place { .. } => P::Place,
        CamOp::Aim { target } => P::Aim { target: who(&target).into() },
        CamOp::Mode { mode } => P::Mode { mode: phone::CamMode::parse(same(scene_core::camcorder::CamMode::NAMES[mode as usize])).ok_or("нет такого режима камеры")? },
        CamOp::Size { size } => P::Size { size: phone::ShotSize::parse(same(scene_core::camcorder::ShotSize::NAMES[size as usize])).ok_or("нет такой крупности")? },
        CamOp::Hint { text } => P::Hint { text },
        CamOp::Start { countdown } => P::Start { countdown },
        CamOp::Stop => P::Stop,
        CamOp::View { name } => return Err(format!("вид «{name}» ставит камера: actor: \"camera\"")),
    })
}

impl Stage {
    /// Команда герою. `queue` — встать в очередь (скрипт), иначе сейчас (сценарий).
    fn order(&mut self, actor: &str, action: Action, queue: bool, now: f32) -> Result<(), String> {
        if matches!(action, Action::Mood { .. }) && !std::mem::replace(&mut self.moods, true) {
            info!("настроения у героев большой карты пока нет: пропускаю");
        }
        let name = who(actor).to_string();
        let line = |text, seconds| Line { actor: name.clone(), text, clip: None, after_pause: false, seconds };
        let list = tasks(action, line)?;
        self.push(&name, list, queue, now);
        Ok(())
    }

    fn push(&mut self, name: &str, list: Vec<Task>, queue: bool, now: f32) {
        let part = self.cast.entry(name.to_string()).or_default();
        if !queue && list.iter().any(Task::moves) {
            part.queue.clear();
            part.now = None;
            part.until = now;
        }
        part.queue.extend(list);
    }
}

/// Команды камере: `actor: "camera"`.
#[allow(clippy::too_many_arguments)]
fn camera(stage: &mut Stage, cam: &mut Camcorder, def: &Def, scene: &Scene, action: Action, now: f32) -> Result<(), String> {
    let cut = |stage: &mut Stage, name: &str| {
        let v = def.0.views.get(name).ok_or_else(|| format!("нет вида «{name}», есть: {}", def.0.views.keys().cloned().collect::<Vec<_>>().join(", ")))?;
        let c = v.get(scene_core::Format::Vertical);
        let to = (v3(c.target), v3(c.direction).normalize(), c.distance, c.fov.unwrap_or(45.0));
        stage.shot = Some(Shot::Move { from: to, to, start: now, seconds: 0.0 });
        Ok(())
    };
    let from = view_of(cam.frame());
    match action {
        Action::Cut { view } => cut(stage, &view),
        Action::Camcorder { op: CamOp::View { name } } => cut(stage, &name),
        Action::Shot { target, direction, distance, fov, duration } => {
            let to = (v3(target), v3(direction).normalize(), distance, fov.unwrap_or(from.3));
            stage.shot = Some(Shot::Move { from, to, start: now, seconds: duration });
            Ok(())
        }
        Action::Zoom { distance, duration } => {
            stage.shot = Some(Shot::Move { from, to: (from.0, from.1, distance, from.3), start: now, seconds: duration });
            Ok(())
        }
        Action::Follow { actor } => {
            stage.shot = actor.map(|a| Shot::Chase { who: who(&a).into(), eye: None });
            Ok(())
        }
        Action::Camcorder { op: CamOp::Place { at: Some(at) } } => {
            let eye = match point(&at) {
                Some((x, z)) => scene.ground(x, z).ok_or("за краем карты")?,
                None => scene.find(who(&at), cam.place())?.at,
            };
            stage.shot = None;
            cam.push("camera", phone::CamOp::Jump { eye: (eye.x, eye.y + 1.3, eye.z) });
            Ok(())
        }
        Action::Camcorder { op: CamOp::Aim { target } } => {
            let name = who(&target);
            let known = matches!(name, "both" | "all" | "player" | "claude") || name.split(',').count() == 3;
            // места и вещи: смотрим чуть выше земли
            let target = if known { name.to_string() } else {
                let p = scene.find(name, cam.place())?.at;
                format!("{}, {}, {}", p.x, p.y + 0.9, p.z)
            };
            stage.shot = None;
            cam.push("camera", phone::CamOp::Aim { target });
            Ok(())
        }
        Action::Camcorder { op } => {
            if matches!(op, CamOp::Mode { .. } | CamOp::Size { .. }) {
                stage.shot = None;
            }
            cam.push("camera", phone_op(op)?);
            Ok(())
        }
        a => Err(format!("{}: камера этого не умеет", a.name())),
    }
}

/// Команды скрипта.
fn listen(
    mut stage: ResMut<Stage>,
    time: Res<Time>,
    def: Res<Def>,
    scene: Scene,
    ways: Option<Res<Ways>>,
    ready: Res<WalkReady>,
    mut cam: ResMut<Camcorder>,
    road: Option<Res<Road>>,
) {
    let now = time.elapsed_secs();
    let all: Vec<Request> = stage.inbox.lock().unwrap().try_iter().collect();
    for req in all {
        let answer = match req.cmd {
            Cmd::Do { actor, action } if actor == "camera" || actor == "scene" => camera(&mut stage, &mut cam, &def, &scene, action, now).map(|_| json!({"ok": true, "ends_in": 0.0})),
            Cmd::Do { actor, action } => {
                let seconds = estimate(&scene, road.as_deref(), who(&actor), &action);
                stage.order(&actor, action, true, now).map(|_| json!({"ok": true, "ends_in": seconds}))
            }
            Cmd::Say { actor, text, seconds, clip, after_pause } => {
                let name = who(&actor).to_string();
                let clip = clip.map(|c| Arc::new(phone::sound::Clip { samples: c.samples.clone() }));
                let long = clip.as_ref().map(|c| c.seconds()).or(seconds).unwrap_or(1.0 + text.chars().count() as f32 * 0.06);
                stage.push(&name, vec![Task::Say(Line { actor: name.clone(), text, clip, after_pause, seconds })], true, now);
                Ok(json!({"ok": true, "ends_in": long}))
            }
            Cmd::State => Ok(state(&stage, &scene, &cam, now, ready.0 && ways.is_some())),
            Cmd::Photo => {
                cam.picture(req.reply);
                continue;
            }
        };
        let _ = req.reply.send(answer);
    }
}

/// Сколько примерно займёт дорога. Точнее ждать через `wait_idle`.
fn estimate(scene: &Scene, road: Option<&Road>, actor: &str, action: &Action) -> f32 {
    let here = scene.people().iter().find(|p| p.name == actor).map(|p| p.at).unwrap_or_default();
    let to = |n: &str| point(n).map(|(x, z)| Vec3::new(x, here.y, z)).or_else(|| scene.find(who(n), here).ok().map(|f| f.at));
    match action {
        Action::WalkTo { to: n } | Action::Sit { seat: n } => to(n).map_or(1.0, |p| 1.0 + p.distance(here) / 1.8),
        Action::Drive { to: n } => to(n).zip(road).map_or(30.0, |(p, r)| {
            let d = (r.along(p) - r.along(here)).rem_euclid(r.length);
            20.0 + d.min(r.length - d) / 11.0
        }),
        a => a.duration(),
    }
}

fn state(stage: &Stage, scene: &Scene, cam: &Camcorder, now: f32, ready: bool) -> Value {
    let r = |x: f32| (x as f64 * 100.0).round() / 100.0;
    let mut actors = vec![];
    for p in scene.people() {
        let part = stage.cast.get(&p.name);
        let busy = part.is_some_and(Part::busy) || cam.speaks(&p.name);
        let left = part.map_or(0.0, |c| (c.until - now).max(0.0));
        let mut names = vec![p.name.as_str()];
        names.extend(match p.name.as_str() {
            "player" => &["aleksey"][..],
            "claude" => &["cube"][..],
            _ => &[],
        });
        for n in names {
            actors.push(json!({
                "name": n, "position": [r(p.at.x), r(p.at.y), r(p.at.z)], "yaw": r(p.yaw.to_degrees()),
                "seat": p.seat.as_ref().map(|s| s.0.key.clone()), "busy_for": if busy { left.max(0.1) } else { 0.0 },
            }));
        }
    }
    json!({"time": now, "ready": ready, "scene": "dusk", "actors": actors, "clip_camera": cam.status()})
}

/// Сценарий: расстановка, запись, шаги по времени, стоп.
struct Play {
    steps: Vec<Step>,
    length: f32,
    cover: Option<f32>,
    /// Голоса реплик, по номеру шага.
    voices: Option<Mutex<Receiver<Vec<Option<Arc<phone::sound::Clip>>>>>>,
    clips: Vec<Option<Arc<phone::sound::Clip>>>,
    phase: Phase,
    next: usize,
    video: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// Мир грузится, голоса готовятся.
    Wait(f32),
    /// Герои расходятся по местам; с какой секунды.
    Places(f32),
    Countdown,
    Rolling(f32),
    /// Всё сыграно; когда.
    Tail(f32),
    Saving,
    Over,
}

impl Play {
    fn new(s: Scenario, video: Option<PathBuf>) -> Self {
        let mut steps = s.steps.clone();
        steps.sort_by(|a, b| a.at.total_cmp(&b.at));
        let say: Vec<Option<(String, String)>> = steps
            .iter()
            .map(|s| if let Action::Say { text, .. } = &s.action { Some((who(&s.actor).to_string(), text.clone())) } else { None })
            .collect();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let made = say
                .iter()
                .map(|s| {
                    let (who, text) = s.as_ref()?;
                    phone::voice::for_actor(who, text).unwrap_or_else(|e| {
                        eprintln!("голос: {e}");
                        None
                    })
                })
                .map(|c| c.map(Arc::new))
                .collect();
            let _ = tx.send(made);
        });
        Self {
            length: s.length(),
            cover: s.cover.as_ref().map(|c| c.at),
            steps,
            voices: Some(Mutex::new(rx)),
            clips: vec![],
            phase: Phase::Wait(0.0),
            next: 0,
            video,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn follow_script(
    mut stage: ResMut<Stage>,
    time: Res<Time>,
    def: Res<Def>,
    scene: Scene,
    ways: Option<Res<Ways>>,
    ready: Res<WalkReady>,
    mut cam: ResMut<Camcorder>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut play) = stage.play.take() else { return };
    let now = time.elapsed_secs();
    let run = |stage: &mut Stage, cam: &mut Camcorder, play: &Play, i: usize| {
        let step = &play.steps[i];
        let r = if step.actor == "camera" || step.actor == "scene" {
            camera(stage, cam, &def, &scene, step.action.clone(), now)
        } else if let Action::Say { text, duration } = &step.action {
            let name = who(&step.actor).to_string();
            let line = Line { actor: name.clone(), text: text.clone(), clip: play.clips.get(i).cloned().flatten(), after_pause: false, seconds: *duration };
            cam.cue(Cue::Say(line));
            Ok(())
        } else {
            stage.order(&step.actor, step.action.clone(), false, now)
        };
        if let Err(e) = r {
            warn!("шаг {} ({:.1} с): {e}", i + 1, step.at);
        }
    };
    let quiet = |stage: &Stage, cam: &Camcorder| !stage.cast.iter().any(|(n, c)| c.busy() || cam.speaks(n));
    match play.phase {
        Phase::Wait(t) => {
            if let Some(rx) = &play.voices {
                let got = rx.lock().unwrap().try_recv();
                if let Ok(c) = got {
                    play.clips = c;
                    play.voices = None;
                }
            }
            let t = if ready.0 && ways.is_some() && play.voices.is_none() { t + time.delta_secs() } else { 0.0 };
            play.phase = Phase::Wait(t);
            if t > 1.0 {
                while play.next < play.steps.len() && play.steps[play.next].at <= 0.001 && !matches!(play.steps[play.next].action, Action::Say { .. }) {
                    run(&mut stage, &mut cam, &play, play.next);
                    play.next += 1;
                }
                info!("герои расходятся по местам");
                play.phase = Phase::Places(now);
            }
        }
        Phase::Places(from) => {
            let calm = quiet(&stage, &cam);
            if (calm && now - from > 1.5) || now - from > 90.0 {
                if !calm {
                    warn!("не все дошли до мест за полторы минуты, начинаю так");
                }
                cam.push("camera", phone::CamOp::Start { countdown: Some(1.5) });
                play.phase = Phase::Countdown;
            }
        }
        Phase::Countdown => match cam.phase() {
            "recording" => {
                info!("сценарий начался");
                play.phase = Phase::Rolling(now);
            }
            _ if cam.trouble().is_some() => play.phase = Phase::Over,
            _ => {}
        },
        Phase::Rolling(from) => {
            let t = now - from;
            while play.next < play.steps.len() && play.steps[play.next].at <= t {
                run(&mut stage, &mut cam, &play, play.next);
                play.next += 1;
            }
            if play.cover.is_some_and(|c| c <= t) {
                play.cover = None;
                cam.push("camera", phone::CamOp::Photo);
            }
            if play.next == play.steps.len() && t >= play.length && !stage.cast.iter().any(|(n, c)| c.holds() || cam.speaks(n)) {
                play.phase = Phase::Tail(now);
            }
        }
        Phase::Tail(from) => {
            if now - from > 1.0 {
                cam.push("camera", phone::CamOp::Stop);
                play.phase = Phase::Saving;
            }
        }
        Phase::Saving => {
            if cam.phase() == "idle" {
                play.phase = Phase::Over;
                if let Some(from) = cam.clip() {
                    let to = play.video.as_ref().map_or(from.clone(), |v| match std::fs::rename(&from, v) {
                        Ok(()) => v.clone(),
                        Err(e) => {
                            warn!("{}: {e}", v.display());
                            from.clone()
                        }
                    });
                    println!("ролик готов: {}", to.display());
                }
            }
        }
        Phase::Over => {
            if play.video.is_some() {
                exit.write(if cam.clip().is_some() { AppExit::Success } else { AppExit::error() });
            }
            stage.over.store(true, Ordering::SeqCst);
            return; // сценарий доигран, дальше гуляем сами
        }
    }
    stage.play = Some(play);
}

/// Каждый делает своё дело и берётся за следующее.
#[allow(clippy::too_many_arguments)]
fn perform(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    time: Res<Time>,
    scene: Scene,
    ways: Option<Res<Ways>>,
    road: Option<Res<Road>>,
    driving: Res<Driving>,
    mut auto: ResMut<Autopilot>,
    mut cam: ResMut<Camcorder>,
    (mut view, mut input): (ResMut<View>, ResMut<PlayerInput>),
    cars: Query<(&Transform, &Vehicle), Without<Walker>>,
    hero: Query<(Entity, &Walker, Has<Led>, Has<Mind>), (With<Player>, Without<Mind>)>,
    led: Query<Entity, With<Led>>,
    mut all: Query<Me>,
) {
    let now = time.elapsed_secs();
    if stage.over.load(Ordering::SeqCst) {
        if !stage.freed && !stage.cast.values().any(Part::holds) {
            stage.freed = true;
            stage.shot = None;
            cam.stage(None);
            (view.fly, view.gaze, view.lens) = (false, None, None);
            auto.stop();
            for e in &led {
                if let Ok(me) = all.get(e) {
                    (input.yaw, input.pitch) = (me.w.yaw, me.w.pitch);
                }
                commands.entity(e).remove::<(Led, Mind)>();
            }
        }
        if stage.freed {
            return;
        }
    }
    let ids: BTreeMap<String, Entity> = scene.people().iter().map(|p| (p.name.clone(), p.entity)).collect();
    let names: Vec<String> = stage.cast.keys().cloned().collect();
    for name in names {
        let Some(&e) = ids.get(&name) else {
            let part = stage.cast.remove(&name);
            warn!("нет героя «{name}», есть: {}; пропускаю {} дел", ids.keys().cloned().collect::<Vec<_>>().join(", "), part.map_or(0, |p| p.queue.len()));
            continue;
        };
        // ноги героя берёт сценарий, только когда они понадобились
        if name == "player"
            && let Ok((e, _, false, false)) = hero.get(e)
        {
            if stage.cast[&name].queue.iter().any(|t| !matches!(t, Task::Say(_) | Task::Gesture(..) | Task::Phone(_))) {
                commands.entity(e).insert((Led, Mind::default()));
                view.leaving = true;
                view.photo = 0.0;
                continue;
            }
        }
        let part = stage.cast.get_mut(&name).unwrap();
        let mut me = all.get_mut(e).ok();
        let wheel = me.as_ref().is_some_and(|m| m.w.seat.as_ref().is_some_and(|s| s.0.kind == SeatKind::Drive));
        let rolls = wheel && driving.car.and_then(|c| cars.get(c).ok()).is_some_and(|c| c.1.speed.abs() > 0.3);
        loop {
            if let Some(task) = &part.now {
                let done = match task {
                    Task::Body(_, wait) => match &me {
                        Some(m) if *wait => {
                            let over = !m.mind.busy();
                            if over && ["застрял", "не пройти", "не добраться", "занято", "не вижу", "пропала"].iter().any(|w| m.mind.result.contains(w)) {
                                warn!("{name}: {}", m.mind.result);
                            }
                            over
                        }
                        _ => now >= part.until,
                    },
                    Task::Wheel => me.as_ref().is_none_or(|m| !m.mind.busy()),
                    Task::Drive(_) => match auto.done.take() {
                        Some(r) => {
                            if let Err(e) = r {
                                warn!("{name}: {e}");
                            }
                            true
                        }
                        None => false,
                    },
                    Task::Say(_) => !cam.speaks(&name),
                    _ => now >= part.until,
                };
                if !done {
                    break;
                }
                part.now = None;
            }
            // пока дом катится, из-за руля не встают
            if rolls && part.queue.front().is_some_and(|t| t.moves() && !matches!(t, Task::Drive(_) | Task::Wheel)) {
                auto.stop();
                break;
            }
            let Some(task) = part.queue.pop_front() else { break };
            debug!("{name}: {task:?}");
            part.until = now;
            let mut order = |order: Order, commands: &mut Commands| -> Result<(), String> {
                let me = me.as_mut().ok_or("этот герой не ходит")?;
                obey(me, order, &scene, ways.as_deref(), commands).map(|_| ())
            };
            let started = match &task {
                Task::Body(o, _) if name == "traveller" => Err(format!("путник стоит на своём камне: {o:?}")),
                Task::Body(Order::Stand, _) => {
                    // сидел или нет — не важно, лишь бы стоял
                    let _ = order(Order::Stand, &mut commands);
                    if wheel {
                        part.queue.push_front(Task::Rest(1.8)); // дом успеет встать на ручник
                    }
                    Ok(())
                }
                Task::Body(o, _) => order(o.clone(), &mut commands),
                Task::Wheel if wheel => Ok(()),
                Task::Wheel => order(Order::Sit { seat: "wheel".into() }, &mut commands),
                Task::Drive(to) => {
                    let at = driving.car.and_then(|c| cars.get(c).ok()).map(|c| c.0);
                    match (at, &road) {
                        (None, _) if wheel => {
                            // дом ещё становится машиной
                            part.queue.push_front(task);
                            break;
                        }
                        (Some(at), Some(road)) if wheel => {
                            let goal = point(to).map(|(x, z)| Ok(Vec3::new(x, at.translation.y, z))).unwrap_or_else(|| scene.find(who(to), at.translation).map(|f| f.at));
                            goal.map(|g| auto.go(road, at.translation, at.rotation * Vec3::X, g))
                        }
                        _ => Err("не за рулём: ехать не на чем".into()),
                    }
                }
                Task::Rest(s) => {
                    part.until = now + s;
                    Ok(())
                }
                Task::Say(l) => {
                    cam.cue(Cue::Say(l.clone()));
                    Ok(())
                }
                Task::Gesture(g, s) => {
                    part.gesture = Some((*g, now, *s));
                    part.until = now + s;
                    Ok(())
                }
                Task::Phone(op) => {
                    cam.push(name.clone(), op.clone());
                    Ok(())
                }
            };
            match started {
                Ok(()) => part.now = Some(task),
                Err(e) => warn!("{name}: {e}"),
            }
        }
    }
}

/// Кадр режиссёра на этот миг.
fn shoot(mut stage: ResMut<Stage>, time: Res<Time>, scene: Scene, space: SpatialQuery, cars: Query<(&Transform, &Vehicle), Without<Walker>>, mut cam: ResMut<Camcorder>) {
    if stage.freed {
        return;
    }
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    let f = match &mut stage.shot {
        None => None,
        Some(Shot::Move { from, to, start, seconds }) => {
            let k = smoother(if *seconds > 0.0 { (now - *start) / *seconds } else { 1.0 });
            let mix = |a: f32, b: f32| lerp(a, b, k);
            Some(frame((from.0.lerp(to.0, k), from.1.lerp(to.1, k).normalize_or(to.1), mix(from.2, to.2), mix(from.3, to.3))))
        }
        Some(Shot::Chase { who, eye }) => scene.people().iter().find(|p| p.name == *who).map(|p| {
            let car = p.seat.as_ref().and_then(|s| cars.get(s.1).ok());
            let (mut goal, look, fov) = match car {
                // дом снимаем спереди сбоку: видно и лица за стеклом, и дорогу
                Some((t, _)) => {
                    let f = (t.rotation * Vec3::X).with_y(0.0).normalize_or(Vec3::X);
                    (t.translation + f * 10.0 + f.cross(Vec3::Y) * -4.2 + Vec3::Y * 2.0, t.translation + Vec3::Y * 1.7 + f * 0.8, 52.0)
                }
                None => {
                    let r = Quat::from_rotation_y(p.yaw);
                    (p.at + r * Vec3::new(0.7, 0.7, 3.1), p.at + Vec3::Y * 0.4, 50.0)
                }
            };
            // не под землёй
            let world = SpatialQueryFilter::from_mask([home_walk::Layer::World]);
            if let Some(h) = space.cast_ray(goal + Vec3::Y * 5.0, Dir3::NEG_Y, 9.0, true, &world) {
                goal.y = goal.y.max(goal.y + 5.0 - h.distance + 0.7);
            }
            // и не за деревом
            let top = look + Vec3::Y * if car.is_some() { 1.2 } else { 0.3 };
            if let Ok(d) = Dir3::new(goal - top) {
                let c = ShapeCastConfig { max_distance: goal.distance(top), ignore_origin_penetration: true, ..default() };
                if let Some(h) = space.cast_shape(&Collider::sphere(0.5), top, Quat::IDENTITY, d, &c, &world) {
                    goal = top + d * h.distance.max(if car.is_some() { 5.5 } else { 1.0 });
                }
            }
            let at = eye.map_or(goal, |e| e.lerp(goal, 1.0 - (-dt * 5.0).exp()));
            *eye = Some(at);
            Frame { eye: at, look, fov }
        }),
    };
    cam.stage(f);
}

/// Жесты те же, что у человечка из сцен: углы берём у его скелета.
fn gestures(stage: Res<Stage>, time: Res<Time>, mut all: Query<(&Name, &mut Acting), With<Walker>>) {
    let now = time.elapsed_secs();
    for (name, mut act) in &mut all {
        let Some((g, from, long)) = stage.cast.get(name.as_str()).and_then(|c| c.gesture) else { continue };
        let p = (now - from) / long.max(0.1);
        if p >= 1.0 {
            if act.gesture_k > 0.0 {
                act.gesture.clear();
                act.gesture_k = 0.0;
            }
            continue;
        }
        let still = rig::Pose([(0.0, 0.0, 0.0); 10]);
        // середина жеста задаёт позу, плавный вход и выход — отдельно
        let full = rig::gesture(&still, g, if g == GestureKind::Nod { p } else { p.clamp(0.2, 0.8) }, now);
        let turn = |b: Bone| {
            let (x, y, z) = full.get(b);
            Quat::from_euler(EulerRot::ZYX, z.to_radians(), y.to_radians(), x.to_radians())
        };
        act.gesture = [(Joint::Spine, Bone::Spine), (Joint::Head, Bone::Neck), (Joint::ArmL, Bone::ShoulderL), (Joint::ArmR, Bone::ShoulderR), (Joint::ForeL, Bone::ElbowL), (Joint::ForeR, Bone::ElbowR)]
            .into_iter()
            .filter(|(_, b)| full.get(*b) != (0.0, 0.0, 0.0))
            .map(|(j, b)| (j, turn(b)))
            .collect();
        act.gesture_k = rig::envelope(p);
    }
}

/// Пока героя ведёт сценарий, окно показывает то же, что камера.
fn window(
    stage: Res<Stage>,
    cam: Res<Camcorder>,
    led: Query<(), With<Led>>,
    mut view: ResMut<View>,
    mut own: Query<&mut Camera, With<dusk_walk::view::WalkCamera>>,
    mut was: Local<bool>,
) {
    if stage.play.as_ref().is_some_and(|p| p.video.is_some()) {
        view.blind = true;
        for mut c in &mut own {
            if c.is_active {
                c.is_active = false;
            }
        }
    }
    let on = !stage.freed && !led.is_empty();
    if on && !*was {
        view.fly = true;
    }
    *was = on;
    if on && view.fly {
        let f = cam.frame();
        let d = (f.look - f.eye).normalize_or(Vec3::NEG_Z);
        view.at = f.eye;
        view.gaze = Some(((-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin()));
        view.lens = Some(f.fov);
    } else if on {
        view.gaze = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: String, seconds: Option<f32>) -> Line {
        Line { actor: "claude".into(), text, clip: None, after_pause: false, seconds }
    }

    #[test]
    fn commands_of_other_scenes_reach_the_valley() {
        assert_eq!(who("aleksey"), "player");
        assert_eq!(who("cube"), "claude");
        let t = tasks(Action::WalkTo { to: "3.5, -2".into() }, line).unwrap();
        assert!(matches!(t[..], [Task::Body(Order::WalkAt { x, z }, true)] if x == 3.5 && z == -2.0));
        let t = tasks(Action::Drive { to: "town".into() }, line).unwrap();
        assert!(matches!(&t[..], [Task::Wheel, Task::Drive(to)] if to == "town"));
        assert!(tasks(Action::ShowSceneInScene, line).is_err());
    }

    #[test]
    fn a_new_walk_cancels_the_old_one_but_a_line_does_not() {
        let mut s = Stage { inbox: Mutex::new(channel().1), over: default(), play: None, cast: default(), shot: None, moods: false, freed: false };
        s.order("cube", Action::WalkTo { to: "fire".into() }, false, 0.0).unwrap();
        s.order("cube", Action::Say { text: "Иду".into(), duration: None }, false, 0.5).unwrap();
        assert_eq!(s.cast["claude"].queue.len(), 2);
        s.order("cube", Action::Sit { seat: "log".into() }, false, 1.0).unwrap();
        assert_eq!(s.cast["claude"].queue.len(), 1);
    }
}
