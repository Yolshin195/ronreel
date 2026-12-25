//! Скрипты Rhai: сценка пишется кодом и сразу играется в живом окне.
//! Функции скрипта — те же команды ядра, что у клавиатуры и MCP:
//!
//! ```rhai
//! sit("cube", "fire_bench_right");          // куб летит к костру и садится
//! say("aleksey", "Привет!");
//! wait_idle("cube");                         // дождаться куба
//! say("cube", "Привет! Что сегодня делаем?", 3.0);
//! gesture("aleksey", "Think");
//! cut("fire");                               // точка съёмки из views
//! ```
//!
//! Команды одного актёра встают в очередь, актёры играют одновременно;
//! `wait`, `wait_idle`, `wait_all` синхронизируют. Каждая команда
//! возвращает, через сколько секунд она закончится: `wait(walk("cube", "dock_end"))`.

use rhai::{Dynamic, Engine, EvalAltResult, Position};
use scene_core::camcorder::{CamMode, CamOp, ShotSize};
use scene_core::{Action, GestureKind, Mood};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::mcp::Bridge;

#[derive(Clone, Default)]
struct Run {
    done: bool,
    /// Строка, на которой скрипт сейчас (для подсветки в панели).
    line: Option<usize>,
    error: Option<String>,
    output: Vec<String>,
}

/// Запущенные скрипты.
#[derive(Clone, Default)]
pub struct Scripts {
    runs: Arc<Mutex<HashMap<u64, Run>>>,
    next: Arc<AtomicU64>,
    /// Растёт при «стоп»: скрипты старше — останавливаются.
    generation: Arc<AtomicU64>,
}

type Res<T> = Result<T, Box<EvalAltResult>>;

fn err(msg: impl Into<String>) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(Dynamic::from(msg.into()), Position::NONE))
}

impl Scripts {
    /// Запустить скрипт; ждать до `wait` и вернуть результат или id.
    pub fn run(&self, bridge: Bridge, code: String, wait: Duration) -> Value {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.generation.load(Ordering::SeqCst);
        self.runs.lock().unwrap().insert(id, Run::default());
        let me = self.clone();
        std::thread::spawn(move || {
            let result = me.execute(id, generation, bridge, &code);
            if let Err(e) = &result {
                eprintln!("скрипт {id}: {e}");
            }
            let mut runs = me.runs.lock().unwrap();
            if let Some(r) = runs.get_mut(&id) {
                r.done = true;
                r.error = result.err();
            }
        });
        let start = Instant::now();
        loop {
            if let Some(v) = self.status(id) {
                if v["done"] == true || start.elapsed() >= wait {
                    return v;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn status(&self, id: u64) -> Option<Value> {
        let runs = self.runs.lock().unwrap();
        let r = runs.get(&id)?;
        Some(json!({
            "id": id,
            "done": r.done,
            "line": r.line,
            "ok": r.done && r.error.is_none(),
            "error": r.error,
            "output": r.output,
            "note": if r.done { "" } else { "скрипт ещё идёт — спроси script_status позже" },
        }))
    }

    pub fn stop_all(&self) -> usize {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.runs.lock().unwrap().values().filter(|r| !r.done).count()
    }

    fn execute(&self, id: u64, generation: u64, bridge: Bridge, code: &str) -> Result<(), String> {
        let mut engine = Engine::new();
        engine.set_max_operations(20_000_000);
        engine.set_max_call_levels(64);

        let counter = self.generation.clone();
        let cancelled = Arc::new(move || counter.load(Ordering::SeqCst) != generation);
        {
            let c = cancelled.clone();
            engine.on_progress(move |_| if c() { Some(Dynamic::from("скрипт остановлен")) } else { None });
        }
        // Отладчик Rhai: на каждом операторе запоминаем его строку. Движок
        // игры об этом не знает — строку показывает только панель.
        {
            let runs = self.runs.clone();
            // Rhai помечает этот API «может измениться», хотя он не устарел.
            #[allow(deprecated)]
            engine.register_debugger(
                |_, dbg| dbg,
                move |_, _event, _node, _source, pos| {
                    if let Some(line) = pos.line() {
                        if let Some(r) = runs.lock().unwrap().get_mut(&id) {
                            r.line = Some(line);
                        }
                    }
                    Ok(rhai::debugger::DebuggerCommand::Next)
                },
            );
        }
        {
            let runs = self.runs.clone();
            engine.on_print(move |s| {
                if let Some(r) = runs.lock().unwrap().get_mut(&id) {
                    r.output.push(s.to_string());
                }
            });
        }

        // Команда ядра: вернуть, через сколько секунд она закончится.
        let act = {
            let b = bridge.clone();
            move |actor: &str, action: Action| -> Res<f64> {
                let v = b.act(actor, action).map_err(err)?;
                Ok(v["ends_in"].as_f64().unwrap_or(0.0))
            }
        };

        let a = act.clone();
        engine.register_fn("walk", move |actor: &str, to: &str| a(actor, Action::WalkTo { to: to.into() }));
        let a = act.clone();
        engine.register_fn("walk", move |actor: &str, x: f64, z: f64| a(actor, Action::WalkTo { to: format!("{x}, {z}") }));
        let a = act.clone();
        engine.register_fn("sit", move |actor: &str, seat: &str| a(actor, Action::Sit { seat: seat.into() }));
        let a = act.clone();
        engine.register_fn("stand", move |actor: &str| a(actor, Action::Stand));
        // Реплика с голосом (у всех, кроме героя человека). Третье — либо
        // секунды, либо что произнести вместо текста («Клод»).
        let say = {
            let b = bridge.clone();
            move |actor: &str, text: &str, read: Option<&str>, secs: Option<f64>, after: bool| -> Res<f64> {
                let v = b.say(actor, text, read, secs.map(|s| s as f32), after).map_err(err)?;
                Ok(v["ends_in"].as_f64().unwrap_or(0.0))
            }
        };
        let a = say.clone();
        engine.register_fn("say", move |actor: &str, text: &str| a(actor, text, None, None, false));
        let a = say.clone();
        engine.register_fn("say", move |actor: &str, text: &str, secs: f64| a(actor, text, None, Some(secs), false));
        let a = say.clone();
        engine.register_fn("say", move |actor: &str, text: &str, read: &str| a(actor, text, Some(read), None, false));
        // …когда человек договорит в микрофон.
        let a = say.clone();
        engine.register_fn("say_after", move |actor: &str, text: &str| a(actor, text, None, None, true));
        let a = say;
        engine.register_fn("say_after", move |actor: &str, text: &str, read: &str| a(actor, text, Some(read), None, true));
        // Камера для роликов.
        let op = {
            let a = act.clone();
            move |actor: &str, op: CamOp| a(actor, Action::Camcorder { op })
        };
        let a = op.clone();
        engine.register_fn("cam_take", move |actor: &str| a(actor, CamOp::Take));
        let a = op.clone();
        engine.register_fn("phone_pocket", move |actor: &str| a(actor, CamOp::Pocket));
        let a = op.clone();
        engine.register_fn("cam_lens", move |lens: &str| a("camera", CamOp::Lens { front: Some(lens == "front") }));
        let b = bridge.clone();
        engine.register_fn("take_photo", move || -> Res<String> {
            Ok(b.keep_photo().map_err(err)?["path"].as_str().unwrap_or("").to_string())
        });
        let a = op.clone();
        engine.register_fn("cam_place", move |actor: &str| a(actor, CamOp::Place { at: None }));
        let a = op.clone();
        engine.register_fn("cam_place", move |actor: &str, at: &str| a(actor, CamOp::Place { at: Some(at.into()) }));
        let a = op.clone();
        engine.register_fn("cam_aim", move |target: &str| a("camera", CamOp::Aim { target: target.into() }));
        let a = op.clone();
        engine.register_fn("cam_view", move |view: &str| a("camera", CamOp::View { name: view.into() }));
        let a = op.clone();
        engine.register_fn("cam_hint", move |text: &str| a("camera", CamOp::Hint { text: text.into() }));
        let a = op.clone();
        engine.register_fn("cam_mode", move |m: &str| -> Res<f64> {
            let mode = CamMode::parse(m).ok_or_else(|| err(format!("cam_mode «{m}»: still, track или fly")))?;
            a("camera", CamOp::Mode { mode })
        });
        let a = op;
        engine.register_fn("cam_size", move |m: &str| -> Res<f64> {
            let size = ShotSize::parse(m).ok_or_else(|| err(format!("cam_size «{m}»: close, medium или wide")))?;
            a("camera", CamOp::Size { size })
        });
        let b = bridge.clone();
        engine.register_fn("rec_start", move || -> Res<()> {
            b.record(CamOp::Start { countdown: None }, 600.0).map(|_| ()).map_err(err)
        });
        let b = bridge.clone();
        engine.register_fn("rec_stop", move || -> Res<String> {
            let v = b.record(CamOp::Stop, 600.0).map_err(err)?;
            Ok(v["last_clip"]["path"].as_str().unwrap_or("").to_string())
        });
        let a = act.clone();
        engine.register_fn("gesture", move |actor: &str, name: &str| -> Res<f64> {
            let g = GestureKind::parse(name).ok_or_else(|| err(format!("нет жеста «{name}»")))?;
            a(actor, Action::Gesture { name: g, duration: None })
        });
        let a = act.clone();
        engine.register_fn("mood", move |actor: &str, name: &str| -> Res<f64> {
            let m = Mood::parse(name).ok_or_else(|| err(format!("нет настроения «{name}»")))?;
            a(actor, Action::Mood { mood: m })
        });
        let a = act.clone();
        engine.register_fn("look_at", move |actor: &str, target: &str| a(actor, Action::LookAt { target: target.into() }));
        let a = act.clone();
        engine.register_fn("turn", move |actor: &str, yaw: f64| a(actor, Action::Face { yaw: yaw as f32 }));
        let a = act.clone();
        engine.register_fn("teleport", move |actor: &str, x: f64, y: f64, z: f64| {
            a(actor, Action::MoveTo { x: x as f32, y: y as f32, z: z as f32, duration: 0.05 })
        });
        let a = act.clone();
        engine.register_fn("cut", move |view: &str| a("camera", Action::Cut { view: view.into() }));
        let a = act.clone();
        engine.register_fn("follow", move |actor: &str| a("camera", Action::Follow { actor: Some(actor.into()) }));
        let a = act.clone();
        engine.register_fn("shot", move |t: rhai::Array, d: rhai::Array, dist: f64, secs: f64| -> Res<f64> {
            let v = |arr: &rhai::Array| -> Res<(f32, f32, f32)> {
                let n = |i: usize| -> Res<f32> {
                    let x = arr.get(i).ok_or_else(|| err("нужно [x, y, z]"))?;
                    x.as_float().map(|f| f as f32).or_else(|_| x.as_int().map(|i| i as f32)).map_err(|_| err("нужно число"))
                };
                Ok((n(0)?, n(1)?, n(2)?))
            };
            a("camera", Action::Shot { target: v(&t)?, direction: v(&d)?, distance: dist as f32, fov: None, duration: secs.max(0.05) as f32 })
        });

        // Ждём по времени сцены: оно совпадает с часами, а на медленной
        // машине (запись без видеокарты) отстаёт вместе с актёрами.
        let (b, c) = (bridge.clone(), cancelled.clone());
        engine.register_fn("wait", move |secs: f64| -> Res<()> {
            let now = || -> Res<f64> { Ok(b.state().map_err(err)?["time"].as_f64().unwrap_or(0.0)) };
            let start = now()?;
            loop {
                if c() {
                    return Err(err("скрипт остановлен"));
                }
                let t = now()?;
                // Сцену вернули в начало — ждать больше нечего.
                if t >= start + secs.clamp(0.0, 600.0) || t < start {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        });
        let (b, c) = (bridge.clone(), cancelled.clone());
        engine.register_fn("wait_idle", move |actor: &str| -> Res<()> {
            b.wait_idle(Some(actor), 600.0, &*c).map(|_| ()).map_err(err)
        });
        let (b, c) = (bridge.clone(), cancelled.clone());
        engine.register_fn("wait_all", move || -> Res<()> { b.wait_idle(None, 600.0, &*c).map(|_| ()).map_err(err) });
        let b = bridge.clone();
        engine.register_fn("state", move || -> Res<Dynamic> {
            let v = b.state().map_err(err)?;
            rhai::serde::to_dynamic(v)
        });

        engine.run(code).map_err(|e| e.to_string())
    }
}
