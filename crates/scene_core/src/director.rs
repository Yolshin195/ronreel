//! Режиссёр — общее ядро команд. Клавиатура, MCP, скрипты Rhai и сценарии
//! RON говорят на одном языке — `Action`. Режиссёр превращает команды
//! «высокого уровня» (дойти до места, сесть, посмотреть на кого-то) в шаги,
//! которые умеет проигрывать движок (путь, посадка, поворот), и помнит, где
//! будет каждый актёр, когда закончит уже назначенное.
//!
//! - в живом режиме команды встают в очередь актёра: следующая начнётся,
//!   когда закончится предыдущая (`queue = true`);
//! - в сценарии RON время задано явно (`queue = false`).

use std::collections::BTreeMap;

use crate::camcorder::CamOp;
use crate::nav::{self, NavDef, XZ};
use crate::scenario::{Action, Scenario, Step};
use crate::set::SceneDef;

/// Скорость шага, м/с.
pub const WALK_SPEED: f32 = 1.5;
/// Имя точки разметки, где сейчас стоит камера для роликов.
pub const CAMERA_POINT: &str = "camera";
/// Сидящий куб: центр над точкой сиденья.
const CUBE_SEAT_LIFT: f32 = 0.78;

/// Что режиссёр знает об актёре: где он будет и когда освободится.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub pos: (f32, f32, f32),
    pub yaw: f32,
    pub seat: Option<String>,
    pub busy_until: f32,
    /// Высота над полом (у куба — парит), у человечка 0.
    pub hover: f32,
    pub rigged: bool,
}

#[derive(Debug, Clone)]
pub struct Director {
    pub nav: NavDef,
    pub actors: BTreeMap<String, Plan>,
}

impl Director {
    pub fn new(scene: &SceneDef, format: crate::Format) -> Self {
        let nav = scene.nav.clone().unwrap_or_default();
        let actors = scene
            .actors
            .iter()
            .map(|(name, a)| {
                let p = *a.spawn.get(format);
                let floor = nav.floor((p.0, p.2));
                let rigged = a.rig.is_some();
                let hover = if rigged { 0.0 } else { (p.1 - floor).max(0.0) };
                let seat = if a.pose == crate::rig::Stance::Sit {
                    nav.seats.iter().find(|(_, s)| dist2((s.at.0, s.at.2), (p.0, p.2)) < 0.3).map(|(n, _)| n.clone())
                } else {
                    None
                };
                (name.clone(), Plan { pos: p, yaw: a.yaw, seat, busy_until: 0.0, hover, rigged })
            })
            .collect();
        Self { nav, actors }
    }

    /// Живой режим: актёр свободен — взять его настоящее положение
    /// (игрок ходит клавишами мимо режиссёра).
    pub fn sync(&mut self, actor: &str, pos: (f32, f32, f32), yaw: f32, seat: Option<String>, now: f32) {
        if let Some(p) = self.actors.get_mut(actor) {
            if p.busy_until <= now {
                p.pos = pos;
                p.yaw = yaw;
                p.seat = seat;
            }
        }
    }

    /// Кто сидит на месте (по плану).
    pub fn occupant(&self, seat: &str) -> Option<&str> {
        self.actors.iter().find(|(_, p)| p.seat.as_deref() == Some(seat)).map(|(n, _)| n.as_str())
    }

    /// Точка на полу по имени: место, точка разметки, актёр или «x, z».
    pub fn resolve(&self, name: &str) -> Result<XZ, String> {
        if let Some(p) = self.nav.place(name) {
            return Ok(p);
        }
        if let Some(a) = self.actors.get(name) {
            return Ok((a.pos.0, a.pos.2));
        }
        let parts: Vec<_> = name.split(',').map(|s| s.trim().parse::<f32>()).collect();
        if let [Ok(x), Ok(z)] = parts[..] {
            return Ok((x, z));
        }
        Err(format!(
            "не знаю место «{name}». Есть точки: {}; места: {}; или «x, z»",
            self.nav.points.keys().cloned().collect::<Vec<_>>().join(", "),
            self.nav.seats.keys().cloned().collect::<Vec<_>>().join(", ")
        ))
    }

    /// Высота точки актёра на полу `p`.
    fn ground(&self, plan: &Plan, p: XZ) -> f32 {
        self.nav.floor(p) + plan.hover
    }

    /// Разобрать команду актёра в шаги. `at` — когда её дали; при `queue`
    /// она начнётся не раньше, чем актёр закончит предыдущие. Возвращает
    /// шаги с временем и меняет план.
    pub fn plan(&mut self, at: f32, actor: &str, action: Action, queue: bool) -> Result<Vec<Step>, String> {
        let camera = actor == "camera" || actor == "scene";
        if camera {
            return Ok(vec![Step { at, actor: actor.into(), action }]);
        }
        let mut plan = self.actors.get(actor).cloned().ok_or_else(|| {
            format!("нет актёра «{actor}». Есть: {}", self.actors.keys().cloned().collect::<Vec<_>>().join(", "))
        })?;
        let mut t = if queue { at.max(plan.busy_until) } else { at };
        let mut steps = Vec::new();
        let step = |t: f32, action: Action| Step { at: t, actor: actor.to_string(), action };

        match action {
            Action::WalkTo { to } => {
                let goal = self.resolve(&to)?;
                if plan.seat.is_some() {
                    steps.push(step(t, Action::Stand));
                    t += Action::SEAT_SECONDS;
                    self.stand_up(&mut plan);
                }
                // к актёру — не вплотную, а рядом
                let goal = if self.actors.contains_key(&to) && to != actor {
                    let from = (plan.pos.0, plan.pos.2);
                    let d = dist2(from, goal).sqrt().max(1e-3);
                    let k = ((d - 0.9) / d).max(0.0);
                    (from.0 + (goal.0 - from.0) * k, from.1 + (goal.1 - from.1) * k)
                } else {
                    goal
                };
                if let Some(s) = self.walk(&mut plan, goal, t)? {
                    t += s.action.duration();
                    steps.push(s);
                }
            }
            Action::Sit { seat } => {
                let s = self.nav.seats.get(&seat).cloned().ok_or_else(|| {
                    format!("нет места «{seat}». Есть: {}", self.nav.seats.keys().cloned().collect::<Vec<_>>().join(", "))
                })?;
                if let Some(who) = self.occupant(&seat).filter(|w| *w != actor) {
                    return Err(format!("место «{seat}» занято: там {who}"));
                }
                if plan.seat.as_deref() == Some(seat.as_str()) {
                    return Ok(vec![]);
                }
                if plan.seat.is_some() {
                    steps.push(step(t, Action::Stand));
                    t += Action::SEAT_SECONDS;
                    self.stand_up(&mut plan);
                }
                if let Some(w) = self.walk(&mut plan, s.stand, t)? {
                    t += w.action.duration();
                    steps.push(w);
                }
                steps.push(step(t, Action::Sit { seat: seat.clone() }));
                t += Action::SEAT_SECONDS;
                plan.pos = if plan.rigged { s.at } else { (s.at.0, s.at.1 + CUBE_SEAT_LIFT, s.at.2) };
                plan.yaw = s.yaw;
                plan.seat = Some(seat);
            }
            Action::Stand => {
                if plan.seat.is_some() {
                    steps.push(step(t, Action::Stand));
                    t += Action::SEAT_SECONDS;
                    self.stand_up(&mut plan);
                }
            }
            Action::LookAt { target } => {
                let p = self.resolve(&target)?;
                let yaw = (p.0 - plan.pos.0).atan2(p.1 - plan.pos.2).to_degrees();
                steps.push(step(t, Action::Face { yaw }));
                plan.yaw = yaw;
            }
            Action::Face { yaw } => {
                steps.push(step(t, Action::Face { yaw }));
                plan.yaw = yaw;
            }
            Action::Path { points, duration } => {
                if let Some(last) = points.last() {
                    plan.pos = *last;
                }
                steps.push(step(t, Action::Path { points, duration }));
                t += duration;
            }
            Action::MoveTo { x, y, z, duration } => {
                plan.pos = (x, y, z);
                steps.push(step(t, Action::MoveTo { x, y, z, duration }));
                t += duration;
            }
            // Взять камеру — подойти к ней, поставить — донести до места.
            // Где камера сейчас, знает точка разметки `CAMERA_POINT`.
            Action::Camcorder { op } => {
                let goal = match &op {
                    CamOp::Take => Some((self.nav.place(CAMERA_POINT).ok_or("камеры на карте нет")?, 1.3)),
                    CamOp::Place { at: Some(to) } => Some((self.resolve(to)?, 0.3)),
                    _ => None,
                };
                if let Some((goal, reach)) = goal {
                    let here = (plan.pos.0, plan.pos.2);
                    if dist2(here, goal) > reach * reach {
                        if plan.seat.is_some() {
                            steps.push(step(t, Action::Stand));
                            t += Action::SEAT_SECONDS;
                            self.stand_up(&mut plan);
                        }
                        let goal = self.nav.nearest_free(goal, nav::RADIUS).unwrap_or(goal);
                        if let Some(s) = self.walk(&mut plan, goal, t)? {
                            t += s.action.duration();
                            steps.push(s);
                        }
                    }
                }
                steps.push(step(t, Action::Camcorder { op }));
            }
            Action::Drive { .. } => return Err("ездить можно только на большой карте (scene: \"dusk\")".into()),
            other => {
                t += other.duration();
                steps.push(step(t - other.duration(), other));
            }
        }
        for s in &mut steps {
            s.actor = actor.to_string();
        }
        plan.busy_until = plan.busy_until.max(t);
        if !queue {
            plan.busy_until = t;
        }
        self.actors.insert(actor.to_string(), plan);
        Ok(steps)
    }

    fn stand_up(&self, plan: &mut Plan) {
        if let Some(seat) = plan.seat.take().and_then(|s| self.nav.seats.get(&s).cloned()) {
            let y = self.nav.floor(seat.stand) + plan.hover;
            plan.pos = (seat.stand.0, y, seat.stand.1);
        }
    }

    /// Путь по разметке до `goal`; `None`, если уже на месте.
    fn walk(&self, plan: &mut Plan, goal: XZ, t: f32) -> Result<Option<Step>, String> {
        let from = (plan.pos.0, plan.pos.2);
        if dist2(from, goal) < 0.01 {
            return Ok(None);
        }
        let pts = if self.nav.walk_circles.is_empty() && self.nav.walk_rects.is_empty() {
            vec![from, goal] // карта без разметки: напрямую
        } else {
            self.nav.path(from, goal).ok_or_else(|| format!("не дойти до ({:.1}, {:.1})", goal.0, goal.1))?
        };
        let len = nav::path_length(&pts);
        let points: Vec<(f32, f32, f32)> = pts.iter().map(|&p| (p.0, self.ground(plan, p), p.1)).collect();
        let duration = (len / WALK_SPEED).max(0.3);
        if let Some(l) = points.last() {
            plan.pos = *l;
        }
        if let [.., a, b] = pts[..] {
            plan.yaw = (b.0 - a.0).atan2(b.1 - a.1).to_degrees();
        }
        Ok(Some(Step { at: t, actor: String::new(), action: Action::Path { points, duration } }))
    }

    /// Развернуть сценарий RON: `WalkTo`, `Sit`, `LookAt` и т.п. становятся
    /// путями и посадками по разметке сцены. Время шагов сохраняется.
    pub fn expand(scenario: &Scenario, scene: &SceneDef) -> Result<Scenario, String> {
        Self::expand_traced(scenario, scene).map(|(s, _)| s)
    }

    /// То же, плюс для каждого получившегося шага — номер исходного шага в
    /// `scenario.steps` (панель редактора подсвечивает по нему строку).
    pub fn expand_traced(scenario: &Scenario, scene: &SceneDef) -> Result<(Scenario, Vec<usize>), String> {
        let mut d = Director::new(scene, scenario.format);
        let mut steps: Vec<(usize, crate::scenario::Step)> = scenario.steps.iter().cloned().enumerate().collect();
        steps.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
        let mut out = Vec::new();
        let mut origin = Vec::new();
        for (i, s) in steps {
            let high = matches!(
                s.action,
                Action::WalkTo { .. } | Action::LookAt { .. } | Action::Sit { .. } | Action::Stand | Action::Drive { .. }
            );
            if high {
                let mut planned = d.plan(s.at, &s.actor, s.action.clone(), false).map_err(|e| format!("шаг {i}: {e}"))?;
                for p in &mut planned {
                    p.actor = s.actor.clone();
                }
                origin.extend(std::iter::repeat_n(i, planned.len()));
                out.extend(planned);
            } else {
                // обычные шаги тоже двигают план (MoveTo, Path)
                if matches!(s.action, Action::MoveTo { .. } | Action::Path { .. }) {
                    let _ = d.plan(s.at, &s.actor, s.action.clone(), false);
                }
                origin.push(i);
                out.push(s);
            }
        }
        let mut sc = scenario.clone();
        sc.steps = out;
        Ok((sc, origin))
    }
}

fn dist2(a: XZ, b: XZ) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::{Floor, Rect, Seat};

    fn scene() -> SceneDef {
        let mut s = SceneDef::from_ron(
            r#"SceneDef(name: "t", background: (0.0, 0.0, 0.0),
                actors: {
                    "a": (spawn: (vertical: (1.0, 0.0, 1.0), landscape: (1.0, 0.0, 1.0)), rig: Humanoid()),
                    "b": (spawn: (vertical: (1.0, 1.2, 3.0), landscape: (1.0, 1.2, 3.0)), parts: [(shape: Sphere(radius: 0.3))]),
                },
                camera: (vertical: (target: (0.0, 0.0, 0.0), direction: (0.0, 0.0, 1.0), distance: 5.0),
                         landscape: (target: (0.0, 0.0, 0.0), direction: (0.0, 0.0, 1.0), distance: 5.0)))"#,
        )
        .unwrap();
        let mut nav = NavDef {
            walk_rects: vec![Rect { min: (0.0, 0.0), max: (4.0, 4.0) }],
            blocks: vec![Rect { min: (1.9, 0.0), max: (2.1, 2.8) }, Rect { min: (1.9, 3.6), max: (2.1, 4.0) }],
            floors: vec![Floor { area: Rect { min: (2.1, 0.0), max: (4.0, 4.0) }, height: 0.6 }],
            ..Default::default()
        };
        nav.seats.insert("chair".into(), Seat { at: (3.0, 0.57, 1.0), yaw: 90.0, stand: (3.0, 1.5) });
        nav.points.insert("door".into(), (2.0, 3.2));
        s.nav = Some(nav);
        s
    }

    #[test]
    fn sit_walks_through_the_door_then_sits() {
        let sc = scene();
        let mut d = Director::new(&sc, crate::Format::Vertical);
        let steps = d.plan(1.0, "a", Action::Sit { seat: "chair".into() }, true).unwrap();
        assert_eq!(steps.len(), 2);
        assert!(matches!(steps[0].action, Action::Path { .. }));
        assert!(matches!(steps[1].action, Action::Sit { .. }));
        assert!(steps[1].at > 1.0 + 3.0);
        if let Action::Path { points, .. } = &steps[0].action {
            assert_eq!(points.last().unwrap().1, 0.6, "в салоне пол выше");
        }
        assert_eq!(d.occupant("chair"), Some("a"));
        // вторая команда ждёт первую
        let more = d.plan(1.0, "a", Action::Say { text: "hi".into(), duration: None }, true).unwrap();
        assert!(more[0].at >= steps[1].at + Action::SEAT_SECONDS - 1e-4);
        // занятое место
        assert!(d.plan(1.0, "b", Action::Sit { seat: "chair".into() }, true).is_err());
    }

    #[test]
    fn walk_keeps_cube_hovering_and_resolves_names() {
        let sc = scene();
        let mut d = Director::new(&sc, crate::Format::Vertical);
        let s = d.plan(0.0, "b", Action::WalkTo { to: "1.0, 0.5".into() }, true).unwrap();
        if let Action::Path { points, .. } = &s[0].action {
            assert!((points.last().unwrap().1 - 1.2).abs() < 1e-4);
        } else {
            panic!()
        }
        assert!(d.resolve("door").is_ok());
        assert!(d.resolve("a").is_ok());
        assert!(d.resolve("nowhere").is_err());
        let f = d.plan(0.0, "a", Action::LookAt { target: "b".into() }, true).unwrap();
        assert!(matches!(f[0].action, Action::Face { .. }));
    }

    #[test]
    fn taking_the_camera_walks_to_it_first() {
        let sc = scene();
        let mut d = Director::new(&sc, crate::Format::Vertical);
        let take = Action::Camcorder { op: CamOp::Take };
        assert!(d.plan(0.0, "a", take.clone(), true).is_err(), "камеры ещё нет");
        d.nav.points.insert(CAMERA_POINT.into(), (1.0, 3.4));
        let s = d.plan(0.0, "a", take.clone(), true).unwrap();
        assert!(matches!(s[0].action, Action::Path { .. }));
        assert_eq!(s.last().unwrap().action, take);
        assert!(s.last().unwrap().at > 1.0, "берёт, только когда дошёл");
        let put = Action::Camcorder { op: CamOp::Place { at: Some("door".into()) } };
        assert_eq!(d.plan(0.0, "a", put, true).unwrap().len(), 2);
        // уже рядом — без лишнего шага
        assert_eq!(d.plan(20.0, "a", Action::Camcorder { op: CamOp::Place { at: None } }, true).unwrap().len(), 1);
    }

    #[test]
    fn expand_turns_walk_into_path() {
        let sc = scene();
        let scenario = Scenario::from_ron(
            r#"Scenario(title: "t", scene: "t", actors: ["a"], steps: [
                (at: 0.5, actor: "a", action: WalkTo(to: "door")),
                (at: 5.0, actor: "a", action: Sit(seat: "chair")),
            ])"#,
        )
        .unwrap();
        let e = Director::expand(&scenario, &sc).unwrap();
        assert!(e.steps.iter().all(|s| !matches!(s.action, Action::WalkTo { .. })));
        assert!(e.steps.iter().any(|s| matches!(s.action, Action::Sit { .. })));
        assert!(e.steps.iter().all(|s| s.actor == "a"));
    }

    #[test]
    fn camper_map_paths_from_fire_into_the_rv() {
        let sc = SceneDef::from_ron(include_str!("../../../assets/scenes/camper.ron")).unwrap();
        let mut d = Director::new(&sc, crate::Format::Vertical);
        assert_eq!(d.actors["aleksey"].seat.as_deref(), Some("fire_bench_left").or(d.actors["aleksey"].seat.as_deref()));
        for seat in ["desk_chair", "driver_seat", "sofa", "river_bench"] {
            let mut dd = d.clone();
            let steps = dd.plan(0.0, "cube", Action::Sit { seat: seat.into() }, true)
                .unwrap_or_else(|e| panic!("{seat}: {e}"));
            assert!(steps.iter().any(|s| matches!(s.action, Action::Sit { .. })), "{seat}");
        }
        let s = d.plan(0.0, "aleksey", Action::Sit { seat: "desk_chair".into() }, true).unwrap();
        if let Action::Path { points, .. } = &s.iter().find(|s| matches!(s.action, Action::Path { .. })).unwrap().action {
            // путь проходит через дверь (z около -0.8 при x около -3.0)
            let through = points.windows(2).any(|w| {
                let (a, b) = (w[0], w[1]);
                if (a.2 + 0.8) * (b.2 + 0.8) > 0.0 {
                    return false;
                }
                let k = (-0.8 - a.2) / (b.2 - a.2);
                let x = a.0 + (b.0 - a.0) * k;
                (-3.41..-2.63).contains(&x)
            });
            assert!(through, "путь через дверь: {points:?}");
        }
    }
}
