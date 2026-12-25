//! Как персонаж исполняет просьбы: каждая превращается в те же желания
//! [`Walker`], что и клавиши человека, — идти, смотреть, сесть. Сквозь стены,
//! мгновенно и на чужое место он не может, как и любой игрок.

use avian3d::prelude::*;
use bevy::prelude::*;
use home_walk::data::{SeatDef, SeatKind};
use home_walk::figure::Acting;
use home_walk::home::{v, Spot};
use home_walk::player::{EYE, FLOAT};
use home_walk::{Led, Walker};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;

use crate::grid::{Block, Path, GAP};
use crate::survey::{Inside, Obstacles, Ways, TIGHT};
use crate::words::{self, Scene};
use crate::{Lantern, Resident};

/// Просьба к персонажу. Словарь один для MCP, скриптов и чего угодно ещё.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// Что вокруг, словами.
    Look,
    /// Чем занят и чем кончилась последняя просьба.
    Status,
    WalkTo { to: String },
    WalkAt { x: f32, z: f32 },
    Follow { who: String },
    Stop,
    Sit { seat: String },
    Stand,
    /// `levels` — громкость речи тридцать раз в секунду; пусто — без голоса.
    Say { text: String, seconds: f32, levels: Vec<f32> },
    Wave,
    LookAt { target: String },
    /// Дверь или тент рядом.
    Use { thing: String },
    /// Перейти в место карты сразу, как клавиши 1…5 у человека.
    Jump { place: String },
    /// Встать на своё место повыше и смотреть вдаль.
    Perch { at: Vec3, yaw: f32 },
    /// Повернуться: радианы, 0 — на −Z.
    Turn { yaw: f32 },
    /// Оказаться в точке карты сразу: так сценарий расставляет героев.
    Put { x: f32, z: f32 },
}

pub type Answer = Result<Value, String>;

pub struct Request {
    pub order: Order,
    pub reply: Sender<Answer>,
}

#[derive(Resource)]
pub struct Inbox(pub Mutex<Receiver<Request>>);

/// Куда идём.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    Point(Vec3),
    /// Человек, вещь или место, которое может ехать.
    Thing(Entity),
}

#[derive(Clone, Debug, PartialEq)]
enum Goal {
    Idle,
    Walk { aim: Aim, near: f32, name: String },
    Follow { who: Entity },
    Sit { spot: Entity, name: String },
    Use { spot: Entity, name: String },
    /// Встать на своё высокое место: камень, край.
    Perch { at: Vec3, yaw: f32 },
}

/// Точка пути: в мире или внутри дома, который может ехать.
#[derive(Clone, Copy, Debug)]
struct Way {
    home: Option<Entity>,
    p: Vec3,
    /// Насколько точно надо пройти.
    near: f32,
    door: bool,
}

/// На какой высоте смотрит, когда просят посмотреть на точку карты.
const POINT_EYES: f32 = 1.2;

type Route = Option<(Vec<Way>, f32)>;

#[derive(Component)]
pub struct Mind {
    goal: Goal,
    /// Что было до посадки пассажиром: за кем шли.
    riding: bool,
    route: Vec<Way>,
    next: usize,
    /// Куда строился путь.
    planned: Vec3,
    plan: Option<Mutex<Receiver<Route>>>,
    /// Лучшее расстояние до точки и сколько секунд без успеха.
    best: f32,
    stuck: f32,
    tries: u32,
    /// Обо что споткнулся, хотя на карте этого нет: где и до какого времени.
    bumps: Vec<(Vec3, f32)>,
    /// Прыжок на камень: куда, как встать и сколько ещё пытаться.
    hop: Option<(Vec3, f32, f32)>,
    /// На что смотрит, пока не занят, и сколько секунд ещё.
    gaze: Option<(Aim, f32)>,
    /// Чем кончилось последнее дело.
    pub result: String,
    pub line: Option<Line>,
}

/// Реплика на экране.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub t: f32,
    pub seconds: f32,
    levels: Vec<f32>,
}

impl Mind {
    /// Смотреть в точку столько секунд: рассказывать в объектив, а не вбок.
    pub fn look(&mut self, at: Vec3, seconds: f32) {
        self.gaze = Some((Aim::Point(at - Vec3::Y * POINT_EYES), seconds));
    }
}

impl Default for Mind {
    fn default() -> Self {
        Self {
            goal: Goal::Idle,
            riding: false,
            route: vec![],
            next: 0,
            planned: Vec3::ZERO,
            plan: None,
            best: f32::MAX,
            stuck: 0.0,
            tries: 0,
            bumps: vec![],
            hop: None,
            gaze: None,
            result: "только что появился".into(),
            line: None,
        }
    }
}

impl Mind {
    fn begin(&mut self, goal: Goal) {
        self.goal = goal;
        self.riding = false;
        self.tries = 0;
        self.bumps.clear();
        self.gaze = None;
        self.replan();
    }

    fn replan(&mut self) {
        self.route.clear();
        self.hop = None;
        self.next = 0;
        self.plan = None;
        self.best = f32::MAX;
        self.stuck = 0.0;
    }

    fn finish(&mut self, what: impl Into<String>) {
        self.goal = Goal::Idle;
        self.replan();
        self.result = what.into();
    }

    pub fn busy(&self) -> bool {
        !matches!(self.goal, Goal::Idle | Goal::Follow { .. })
    }

    /// Что сейчас делает, словами.
    pub fn doing(&self, w: &Walker) -> String {
        match &self.goal {
            Goal::Idle if w.seat.is_some() => format!("сидит: {}", w.seat.as_ref().map(|s| s.0.label.to_lowercase()).unwrap_or_default()),
            Goal::Idle => "стоит".into(),
            Goal::Walk { name, .. } => format!("идёт: {name}"),
            Goal::Follow { .. } if self.riding => "едет пассажиром".into(),
            Goal::Follow { .. } => "идёт следом за человеком".into(),
            Goal::Sit { name, .. } => format!("идёт сесть: {name}"),
            Goal::Use { name, .. } => format!("идёт к двери: {name}"),
            Goal::Perch { .. } => "идёт к своему камню".into(),
        }
    }
}

/// Тело, которым распоряжается ум: всё, что меняется за один шаг.
#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
pub struct Me {
    pub e: Entity,
    pub mind: &'static mut Mind,
    pub w: &'static mut Walker,
    pub act: &'static mut Acting,
    pub tf: &'static mut Transform,
    pub pos: &'static mut Position,
    pub vel: &'static mut LinearVelocity,
    pub off: Has<RigidBodyDisabled>,
}

impl MeItem<'_, '_> {
    fn put(&mut self, center: Vec3) {
        self.tf.translation = center;
        self.pos.0 = center;
        self.vel.0 = Vec3::ZERO;
    }

    /// Сесть: дальше тело держит само место, пусть даже оно едет.
    fn settle(&mut self, commands: &mut Commands, seat: &SeatDef, home: Entity, turn: f32) {
        self.w.walk = Vec2::ZERO;
        self.w.yaw = seat.yaw.to_radians() + turn;
        self.w.pitch = 0.0;
        self.w.seat = Some((seat.clone(), home));
        // сидит внутри коробок дома: пусть они его не толкают
        commands.entity(self.e).insert((RigidBodyDisabled, ColliderDisabled));
    }

    /// Встать: ноги в точку выхода. На ходу пола под ногами нет.
    fn rise(&mut self, commands: &mut Commands, scene: &Scene) {
        // водитель встаёт сам: дом под ним уже стоит
        if self.w.seat.as_ref().is_some_and(|s| s.0.kind != SeatKind::Drive && scene.rolling(s.1)) {
            return;
        }
        let Some((s, home)) = self.w.seat.take() else { return };
        self.put(scene.world(Some(home), v(s.exit)) + Vec3::Y * (FLOAT + 0.02));
        commands.entity(self.e).remove::<(RigidBodyDisabled, ColliderDisabled)>();
    }
}

/// Просьбы Claude из MCP. Ответ сразу: долгое только начинается, как идут
/// дела, скажет `Status`.
pub fn hear(inbox: Option<Res<Inbox>>, scene: Scene, ways: Option<Res<Ways>>, mut me: Query<Me, With<Lantern>>, mut commands: Commands) {
    let (Some(inbox), Ok(mut me)) = (inbox, me.single_mut()) else { return };
    let inbox = inbox.0.lock().unwrap();
    while let Ok(req) = inbox.try_recv() {
        let _ = req.reply.send(obey(&mut me, req.order, &scene, ways.as_deref(), &mut commands));
    }
}

/// Взяться за просьбу. Кто просит, телу всё равно.
pub fn obey(me: &mut MeItem, order: Order, scene: &Scene, ways: Option<&Ways>, commands: &mut Commands) -> Answer {
    let ok = |s: String| Ok(json!({ "ok": s }));
    let here = me.tf.translation;
    match order {
        Order::Look => Ok(words::around(scene, me.e, here, &me.w, &me.mind)),
        Order::Status => {
            let left: f32 = if me.mind.busy() { scene_distance(scene, &me.mind, here) } else { 0.0 };
            Ok(json!({"busy": me.mind.busy(), "doing": me.mind.doing(&me.w), "distance_left": words::round(left), "last_result": me.mind.result,
                      "speaking": me.mind.line.is_some(), "ready": ways.is_some()}))
        }
        _ if ways.is_none() => Err("карта ещё загружается, попробуй через несколько секунд".into()),
        Order::WalkTo { to } => scene.find(&to, here).map(|t| {
            let aim = if t.entity == Entity::PLACEHOLDER { Aim::Point(t.at) } else { Aim::Thing(t.entity) };
            me.mind.begin(Goal::Walk { aim, near: t.near, name: t.name.clone() });
            json!({"started": format!("иду: {}", t.name), "distance": (t.at - here).with_y(0.0).length().round()})
        }),
        Order::WalkAt { x, z } => {
            let y = ways.and_then(|w| w.0.index(Vec3::new(x, 0.0, z)).map(|i| w.0.height[i])).filter(|y| *y > -1e6);
            match y {
                Some(y) => {
                    let p = Vec3::new(x, y, z);
                    me.mind.begin(Goal::Walk { aim: Aim::Point(p), near: 0.25, name: format!("{x:.1}, {z:.1}") });
                    Ok(json!({"started": format!("иду в точку {x:.1}, {z:.1}"), "distance": (p - here).with_y(0.0).length().round()}))
                }
                None => Err("эта точка за краем карты".into()),
            }
        }
        Order::Follow { who } => scene.find(&who, here).and_then(|t| {
            if !t.person {
                return Err(format!("идти следом можно за человеком, а это — {}", t.name));
            }
            me.mind.begin(Goal::Follow { who: t.entity });
            ok(format!("иду следом: {}", t.name))
        }),
        Order::Stop => {
            me.mind.finish("остановился, как просили");
            ok("стою на месте".into())
        }
        Order::Sit { seat } => scene.seat(&seat, here).map(|(spot, name)| {
            me.mind.begin(Goal::Sit { spot, name: name.clone() });
            json!({"started": format!("иду сесть: {name}")})
        }),
        Order::Stand => {
            if me.w.seat.is_some() {
                me.mind.finish("встал");
                me.rise(commands, scene);
                if me.w.seat.is_some() {
                    return Err("на ходу не встать: дом едет".into());
                }
                ok("встал".into())
            } else {
                Err("я и так не сижу".into())
            }
        }
        Order::Say { text, seconds, levels } => {
            me.mind.line = Some(Line { text, t: 0.0, seconds: seconds.clamp(1.0, 60.0), levels });
            Ok(json!({"saying_for_seconds": words::round(seconds)}))
        }
        Order::Wave => {
            me.act.wave = 2.6;
            if let Some(p) = scene.human() {
                me.mind.gaze = Some((Aim::Thing(p), 6.0));
            }
            ok("машу рукой".into())
        }
        Order::LookAt { target } => scene.find(&target, here).map(|t| {
            let aim = if t.entity == Entity::PLACEHOLDER { Aim::Point(t.at) } else { Aim::Thing(t.entity) };
            me.mind.gaze = Some((aim, 60.0));
            json!({"ok": format!("смотрю: {}", t.name)})
        }),
        Order::Use { thing } => scene.usable(&thing, here).map(|(spot, name)| {
            me.mind.begin(Goal::Use { spot, name: name.clone() });
            json!({"started": name})
        }),
        Order::Perch { at, yaw } => {
            me.mind.begin(Goal::Perch { at, yaw });
            ok("иду на своё место".into())
        }
        Order::Turn { yaw } => {
            me.mind.gaze = Some((Aim::Point(here + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 6.0 - Vec3::Y * (1.2 - EYE)), 60.0));
            ok("поворачиваюсь".into())
        }
        Order::Put { x, z } => {
            let ways = ways.unwrap();
            let p = ways.0.nearest(Vec3::new(x, here.y, z), 2.0, |i| ways.0.cost[i] != 0).map(|i| ways.0.center(i)).ok_or("в этой точке не встать")?;
            if me.w.seat.is_some() {
                me.rise(commands, scene);
            }
            me.mind.finish("на месте");
            me.put(Vec3::new(x, p.y, z) + Vec3::Y * (FLOAT + 0.05));
            commands.entity(me.e).insert(RigidBodyDisabled);
            ok("на месте".into())
        }
        Order::Jump { .. } if me.w.seat.as_ref().is_some_and(|s| scene.rolling(s.1)) => Err("на ходу не встать".into()),
        Order::Jump { place } => scene.place(&place).map(|(name, at, yaw)| {
            if me.w.seat.is_some() {
                me.rise(commands, scene);
            }
            // человек там встаёт ровно на место, поэтому берём шаг в сторону
            let side = Quat::from_rotation_y(yaw) * Vec3::X * 1.1;
            let ways = ways.unwrap();
            let p = ways.0.nearest(at + side, 2.0, |i| ways.0.cost[i] != 0).map(|i| ways.0.center(i)).unwrap_or(at);
            me.mind.finish(format!("теперь здесь: {name}"));
            me.put(p + Vec3::Y * (FLOAT + 0.05));
            me.w.yaw = yaw;
            commands.entity(me.e).insert(RigidBodyDisabled);
            json!({"ok": format!("теперь здесь: {name}")})
        }),
    }
}

fn scene_distance(scene: &Scene, mind: &Mind, here: Vec3) -> f32 {
    let mut at = here;
    let mut sum = 0.0;
    for w in mind.route.iter().skip(mind.next) {
        let p = scene.world(w.home, w.p);
        sum += (p - at).with_y(0.0).length();
        at = p;
    }
    if mind.route.is_empty() { (mind.planned - here).with_y(0.0).length() } else { sum }
}

/// Построить путь. Внутри домов — по их мелкой сетке, снаружи — по карте.
#[allow(clippy::too_many_arguments)]
fn plan(ways: &Ways, scene: &Scene, blocks: Vec<Block>, from: Vec3, goal: Vec3, near: f32) -> Receiver<Route> {
    let (tx, rx) = channel();
    let grid = ways.0.clone();
    let inside = |p: Vec3| {
        let (e, h, t) = scene.home_at(p + Vec3::Y * (EYE + FLOAT))?;
        let i = Inside::new(h, t, &blocks)?;
        Some((e, *t, i))
    };
    let (a, b) = (inside(from), inside(goal));
    std::thread::spawn(move || {
        let run = || -> Route {
            let mut out: Vec<Way> = vec![];
            let mut short = 0.0;
            let mut room = |(e, t, i): &(Entity, GlobalTransform, Inside), p: Vec3, q: Vec3, near: f32, out: &mut Vec<Way>| {
                let _ = t;
                let flat = |p: Vec3| Vec3::new(p.x, i.floor, p.z);
                if let Some(Path { points, short: s }) = i.grid.path(flat(p), flat(q), near, &i.blocks, TIGHT) {
                    out.extend(points.into_iter().skip(1).map(|p| Way { home: Some(*e), p, near: 0.12, door: false }));
                    short = s;
                }
            };
            let local = |t: &GlobalTransform, p: Vec3| t.affine().inverse().transform_point3(p);
            if let (Some(a), Some(b)) = (&a, &b)
                && a.0 == b.0
            {
                room(a, local(&a.1, from), local(&b.1, goal), near, &mut out);
                return Some((out, short));
            }
            let mut start = from;
            if let Some(a) = &a {
                room(a, local(&a.1, from), a.2.inner, 0.0, &mut out);
                out.push(Way { home: Some(a.0), p: a.2.inner, near: 0.14, door: true });
                out.push(Way { home: Some(a.0), p: a.2.outer, near: 0.2, door: false });
                start = a.1.transform_point(a.2.outer);
            }
            let (end, n) = match &b {
                Some(b) => (b.1.transform_point(b.2.outer), 0.0),
                None => (goal, near),
            };
            let p = grid.path(start, end, n, &blocks, GAP)?;
            let last = p.points.len().saturating_sub(1);
            out.extend(p.points.iter().enumerate().skip(1).map(|(k, p)| Way { home: None, p: *p, near: if k == last { 0.15 } else { 0.3 }, door: false }));
            match &b {
                Some(b) if p.short < 1.0 => {
                    out.push(Way { home: Some(b.0), p: b.2.outer, near: 0.18, door: true });
                    out.push(Way { home: Some(b.0), p: b.2.inner, near: 0.14, door: false });
                    room(b, b.2.inner, local(&b.1, goal), near, &mut out);
                }
                _ => short = p.short,
            }
            Some((out, short))
        };
        let _ = tx.send(run());
    });
    rx
}

/// Поворот к цели, не быстрее `rate` радиан в секунду.
fn turn(w: &mut Walker, yaw: f32, rate: f32, dt: f32) {
    let d = (yaw - w.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    w.yaw += d.clamp(-rate * dt, rate * dt);
}

fn yaw_to(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}

/// Один шаг к текущей цели — для каждого, кого ведёт не человек.
pub fn think(time: Res<Time>, ways: Option<Res<Ways>>, scene: Scene, obstacles: Obstacles, mut commands: Commands, mut all: Query<Me, Or<(With<Resident>, With<Led>)>>) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for mut me in &mut all {
        me.w.walk = Vec2::ZERO;
        me.w.run = false;
        me.w.jump = false;
        if let Some(ways) = &ways {
            step(&mut me, ways, &scene, &obstacles, &mut commands, dt, now);
        }
    }
}

fn step(me: &mut MeItem, ways: &Ways, scene: &Scene, obstacles: &Obstacles, commands: &mut Commands, dt: f32, now: f32) {
    let feet = me.tf.translation - Vec3::Y * FLOAT;

    // за кем идём, тот за рулём: едем пассажиром
    let mut ride = None;
    if let Goal::Follow { who } = me.mind.goal {
        ride = scene.person(who).and_then(|p| p.seat.as_ref()).filter(|s| s.0.kind == SeatKind::Drive).map(|s| s.1);
        if me.mind.riding {
            if me.w.seat.as_ref().is_some_and(|s| Some(s.1) == ride) {
                return gaze(me, scene, dt);
            }
            if me.w.seat.as_ref().is_some_and(|s| scene.rolling(s.1)) {
                return; // водитель встал, но дом ещё не замер
            }
            me.mind.riding = false;
        }
    }

    // куда надо сейчас
    let (aim, near) = match &me.mind.goal {
        Goal::Idle => return gaze(me, scene, dt),
        Goal::Walk { aim, near, .. } => (*aim, *near),
        Goal::Perch { at, .. } => (Aim::Point(*at), 1.0),
        Goal::Follow { who } => (Aim::Thing(*who), 1.7),
        Goal::Sit { spot, .. } => (Aim::Thing(*spot), 0.3),
        Goal::Use { spot, .. } => (Aim::Thing(*spot), 1.1),
    };
    let who = match aim {
        Aim::Thing(e) => Some(e),
        Aim::Point(_) => None,
    };
    // место в доме, который сейчас машина: садятся от двери
    let berth = match (&me.mind.goal, ride) {
        (_, Some(home)) => scene.passenger(home, feet).map(|s| (s, home)),
        (Goal::Sit { spot, .. }, None) => scene.spot(*spot).map(|(_, home)| (*spot, home)).filter(|(_, h)| scene.rolling(*h)),
        _ => None,
    };
    let target = match (berth, aim) {
        (Some((_, home)), _) => scene.doorstep(home),
        (None, Aim::Point(p)) => Some(p),
        (None, Aim::Thing(e)) => scene.at(e).map(|p| if scene.is_person(e) { p - Vec3::Y * FLOAT } else { p }),
    };
    let Some(target) = target else {
        return me.mind.finish("цель пропала с карты");
    };

    // сидя никуда не дойти
    if me.w.seat.is_some() {
        me.rise(commands, scene);
        if me.w.seat.is_some() {
            return me.mind.finish("на ходу не встать: попроси ещё раз, когда остановимся");
        }
        return me.mind.replan();
    }
    if let Some((spot, home)) = berth {
        let inside = scene.home_at(me.tf.translation + Vec3::Y * EYE).is_some_and(|h| h.0 == home);
        if inside || (target - feet).with_y(0.0).length() < 1.5 {
            if let Some((Spot::Seat(s), _)) = scene.spot(spot) {
                me.settle(commands, s, home, scene.turn_of(home));
                me.mind.replan();
                if let Goal::Sit { name, .. } = &me.mind.goal {
                    let done = format!("сел: {name}");
                    me.mind.finish(done);
                } else {
                    me.mind.riding = true;
                }
            }
            return;
        }
    }
    if me.off {
        return; // под ногами ещё нет земли
    }
    if let Some((p, yaw, left)) = me.mind.hop {
        return hop(me, feet, p, yaw, left - dt);
    }

    let flat = (target - feet).with_y(0.0);
    let level = (target.y - feet.y).abs() < 1.3;
    if matches!(me.mind.goal, Goal::Follow { .. }) && berth.is_none() && level && flat.length() < if me.mind.route.is_empty() { 2.6 } else { 1.8 } {
        me.mind.replan();
        turn(&mut me.w, yaw_to(flat), 5.0, dt);
        me.w.pitch = 0.0;
        return;
    }

    // путь: строится в стороне, а при движущейся цели перестраивается
    if let Some(rx) = &me.mind.plan {
        let got = rx.lock().unwrap().try_recv();
        match got {
            Ok(Some((route, _))) => {
                me.mind.replan();
                me.mind.route = route;
            }
            Ok(None) => {
                me.mind.plan = None;
                return me.mind.finish("не вижу, как отсюда выйти");
            }
            Err(_) if me.mind.route.is_empty() => return,
            Err(_) => {}
        }
    }
    let moved = (target - me.mind.planned).with_y(0.0).length();
    if me.mind.plan.is_none() && (me.mind.route.is_empty() || moved > 1.2 || (moved > 0.5 && flat.length() < 6.0)) {
        me.mind.bumps.retain(|b| b.1 > now);
        let mut blocks = obstacles.list(me.e, who);
        blocks.extend(me.mind.bumps.iter().map(|b| Block::new(b.0 + Vec3::Y * 0.9, Quat::IDENTITY, Vec3::new(0.15, 0.8, 0.15))));
        me.mind.planned = target;
        me.mind.plan = Some(Mutex::new(plan(ways, scene, blocks, feet, target, near)));
        if me.mind.route.is_empty() {
            return;
        }
    }

    // шаг к ближайшей точке пути
    while let Some(way) = me.mind.route.get(me.mind.next).copied() {
        let p = scene.world(way.home, way.p);
        if (p - feet).with_y(0.0).length() > way.near || (p.y - feet.y).abs() > 1.6 {
            break;
        }
        me.mind.next += 1;
        me.mind.best = f32::MAX;
        me.mind.stuck = 0.0;
    }
    let Some(way) = me.mind.route.get(me.mind.next).copied() else {
        return arrive(me, scene, commands, feet, target, near);
    };
    let p = scene.world(way.home, way.p);
    let d = (p - feet).with_y(0.0);
    // дверь открываем заранее, чтобы не упереться
    if let Some(home) = way.home.filter(|_| way.door)
        && d.length() < 1.6
    {
        scene.open_door(home, commands);
    }
    let left = scene_distance(scene, &me.mind, feet);
    turn(&mut me.w, yaw_to(d), 14.0, dt);
    me.w.pitch = 0.0;
    // идём, куда надо, даже пока голова ещё поворачивается
    let local = Quat::from_rotation_y(-me.w.yaw) * d.normalize_or_zero();
    let slow = if way.home.is_some() { 0.62 } else { (0.45 + d.length()).min(1.0) };
    me.w.walk = Vec2::new(local.x, -local.z) * slow;
    let hurry = match me.mind.goal {
        Goal::Follow { .. } => 5.0,
        Goal::Perch { .. } => f32::MAX,
        _ => 14.0,
    };
    me.w.run = way.home.is_none() && left > hurry;

    if d.length() < me.mind.best - 0.12 {
        me.mind.best = d.length();
        me.mind.stuck = 0.0;
    }
    me.mind.stuck += dt;
    if me.mind.stuck > 1.6 {
        me.mind.tries += 1;
        if me.mind.tries > 6 {
            let what = words::near_name(scene, feet);
            return me.mind.finish(format!("застрял и не дошёл{what}, осталось {left:.0} м"));
        }
        let ahead = feet + d.normalize_or_zero() * 0.5;
        me.mind.bumps.push((ahead, now + 25.0));
        me.mind.replan();
    }
}

/// Запрыгнуть на камень: разбег, прыжок, замереть.
fn hop(me: &mut MeItem, feet: Vec3, p: Vec3, yaw: f32, left: f32) {
    let d = (p - feet).with_y(0.0);
    me.mind.hop = Some((p, yaw, left));
    if d.length() < 0.16 && (p.y - feet.y).abs() < 0.3 {
        me.w.yaw = yaw;
        me.mind.hop = None;
        return me.mind.finish("на своём камне");
    }
    if left <= 0.0 {
        me.mind.hop = None;
        return me.mind.finish("не забрался");
    }
    me.w.yaw = yaw_to(d);
    me.w.walk = Vec2::Y * (d.length() * 2.5).clamp(0.25, 1.0);
    me.w.jump = p.y - feet.y > 0.3 && d.length() < 1.15;
}

/// Дошёл до конца пути: довершить дело.
fn arrive(me: &mut MeItem, scene: &Scene, commands: &mut Commands, feet: Vec3, target: Vec3, near: f32) {
    let far = (target - feet).with_y(0.0).length();
    match me.mind.goal.clone() {
        Goal::Sit { spot, name } => {
            if far > 2.0 {
                return me.mind.finish(format!("до места не добраться ({name}): осталось {far:.1} м"));
            }
            if scene.taken(spot) {
                return me.mind.finish(format!("место уже занято: {name}"));
            }
            if let Some((Spot::Seat(s), home)) = scene.spot(spot) {
                me.settle(commands, s, home, scene.turn_of(home));
                me.mind.finish(format!("сел: {name}"));
            }
        }
        Goal::Use { spot, name } => {
            if far > 2.2 {
                return me.mind.finish(format!("не дотянуться ({name}): осталось {far:.1} м"));
            }
            me.w.yaw = yaw_to(target - feet);
            if let Some((s, _)) = scene.spot(spot) {
                scene.flip(s, commands);
            }
            me.mind.finish(format!("готово: {name}"));
        }
        Goal::Perch { at, yaw } => {
            if far > 2.2 {
                return me.mind.finish("к камню не подойти");
            }
            me.mind.hop = Some((at, yaw, 4.0));
        }
        Goal::Walk { name, aim, .. } => {
            let short = (far - near).max(0.0);
            me.mind.gaze = Some((aim, 20.0));
            me.mind.finish(if short > 1.2 { format!("дальше не пройти: {name}, осталось {short:.0} м") } else { format!("на месте: {name}") });
        }
        Goal::Follow { .. } => me.mind.replan(),
        Goal::Idle => {}
    }
}

/// Свободен — смотрит, куда просили, а если рядом человек, то на него.
fn gaze(me: &mut MeItem, scene: &Scene, dt: f32) {
    let eye = me.tf.translation + Vec3::Y * EYE;
    if let Some((_, t)) = &mut me.mind.gaze {
        *t -= dt;
        if *t <= 0.0 {
            me.mind.gaze = None;
        }
    }
    let at = match me.mind.gaze {
        Some((Aim::Point(p), _)) => Some(p + Vec3::Y * POINT_EYES),
        Some((Aim::Thing(t), _)) => scene.eyes(t),
        None if me.act.shade => None,
        None => scene.human().and_then(|h| scene.eyes(h)).filter(|p| p.distance(eye) < 9.0),
    };
    let Some(d) = at.map(|p| p - eye).filter(|d| d.with_y(0.0).length() > 0.3) else { return };
    turn(&mut me.w, yaw_to(d), 3.0, dt);
    let pitch = d.y.atan2(d.with_y(0.0).length()).clamp(-0.6, 0.6);
    me.w.pitch += (pitch - me.w.pitch) * (1.0 - (-dt * 4.0).exp());
}

/// Реплика идёт своим временем: губ у фонаря нет, говорит свет.
pub fn talk(time: Res<Time>, mut all: Query<(&mut Mind, &mut Acting), With<Resident>>) {
    for (mut mind, mut act) in &mut all {
        // без своей реплики молчим: голосом может вести и телефон
        let Some(line) = &mut mind.line else { continue };
        line.t += time.delta_secs();
        let t = line.t;
        act.voice = if line.levels.is_empty() {
            // без звука — ровный ритм слогов
            if t < line.seconds - 0.4 { 0.55 + 0.35 * (t * 13.0).sin() * (t * 3.7).sin() } else { 0.0 }
        } else {
            line.levels.get((t * 30.0) as usize).copied().unwrap_or(0.0)
        };
        if t > line.seconds {
            mind.line = None;
            act.voice = 0.0;
        }
    }
}

/// Человек перенёсся клавишей в другое место — кто шёл за ним, тоже.
pub fn keep_up(mut go: MessageReader<dusk_walk::GoTo>, walk: Option<Res<dusk_walk::Walk>>, ways: Option<Res<Ways>>, mut commands: Commands, mut all: Query<Me, With<Resident>>) {
    let (Some(n), Some(walk), Some(ways)) = (go.read().last().map(|g| g.0), walk, ways) else { return };
    let Some(s) = walk.0.starts.get(n) else { return };
    for mut me in &mut all {
        if !matches!(me.mind.goal, Goal::Follow { .. }) || me.w.seat.is_some() {
            continue;
        }
        let side = Quat::from_rotation_y(s.3.to_radians()) * Vec3::new(1.2, 0.0, 0.6);
        let Some(i) = ways.0.nearest(s.2 + side, 2.5, |i| ways.0.cost[i] != 0) else { continue };
        me.mind.replan();
        me.w.yaw = s.3.to_radians();
        me.put(ways.0.center(i) + Vec3::Y * (FLOAT + 0.05));
        commands.entity(me.e).insert(RigidBodyDisabled);
    }
}
