//! Локальный MCP-сервер внутри игры (Streamable HTTP, JSON-RPC 2.0):
//! `http://127.0.0.1:8765/mcp`. Инструменты — тонкая обёртка над ядром
//! команд (live.rs → режиссёр → timeline): любой актёр, камера, ожидание,
//! состояние сцены и скрипты Rhai (`run_script`).
//!
//! Подключить к Claude Code: `claude mcp add --transport http ronreel http://127.0.0.1:8765/mcp`.

use scene_core::{Action, GestureKind, Mood};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

use crate::live::{Cmd, Request};
use crate::script::Scripts;

/// Мост из потоков сервера и скриптов в игру.
#[derive(Clone)]
pub struct Bridge {
    pub tx: Sender<Request>,
}

impl Bridge {
    pub fn call(&self, cmd: Cmd) -> Result<Value, String> {
        let (reply, rx) = channel();
        self.tx.send(Request { cmd, reply }).map_err(|_| "игра закрыта".to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "игра не ответила".to_string())?
    }

    pub fn act(&self, actor: &str, action: Action) -> Result<Value, String> {
        self.call(Cmd::Do { actor: actor.to_string(), action })
    }

    pub fn state(&self) -> Result<Value, String> {
        self.call(Cmd::State)
    }

    /// Ждать, пока актёр (или все) не закончит назначенное.
    pub fn wait_idle(&self, actor: Option<&str>, limit: f32, cancel: &dyn Fn() -> bool) -> Result<Value, String> {
        let start = Instant::now();
        loop {
            let st = self.state()?;
            let busy = st["actors"].as_array().map(|a| {
                a.iter().any(|x| {
                    actor.is_none_or(|n| x["name"] == n) && x["busy_for"].as_f64().unwrap_or(0.0) > 0.0
                })
            });
            if busy == Some(false) {
                return Ok(json!({"ok": true, "waited": start.elapsed().as_secs_f32()}));
            }
            if start.elapsed().as_secs_f32() > limit || cancel() {
                return Ok(json!({"ok": false, "waited": start.elapsed().as_secs_f32(), "note": "ещё занят"}));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Разобрать аргументы инструмента в действие ядра.
pub fn tool_action(name: &str, a: &Value) -> Result<(String, Action), String> {
    let s = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_string);
    let f = |k: &str| a.get(k).and_then(Value::as_f64).map(|x| x as f32);
    let actor = || s("actor").ok_or("нужен actor (имя персонажа)".to_string());
    let v3 = |k: &str| -> Option<(f32, f32, f32)> {
        let arr = a.get(k)?.as_array()?;
        Some((arr.first()?.as_f64()? as f32, arr.get(1)?.as_f64()? as f32, arr.get(2)?.as_f64()? as f32))
    };
    Ok(match name {
        "walk_to" => {
            let to = match (s("to"), f("x"), f("z")) {
                (Some(t), _, _) => t,
                (None, Some(x), Some(z)) => format!("{x}, {z}"),
                _ => return Err("нужно to (точка, место, актёр) или x и z".into()),
            };
            (actor()?, Action::WalkTo { to })
        }
        "sit" => (actor()?, Action::Sit { seat: s("seat").ok_or("нужно seat")? }),
        "stand_up" => (actor()?, Action::Stand),
        "say" => (actor()?, Action::Say { text: s("text").ok_or("нужно text")?, duration: f("seconds") }),
        "gesture" => {
            let n = s("name").ok_or("нужно name")?;
            let g = GestureKind::parse(&n).ok_or(format!("нет жеста «{n}»"))?;
            (actor()?, Action::Gesture { name: g, duration: f("seconds") })
        }
        "set_mood" => {
            let n = s("mood").ok_or("нужно mood")?;
            let m = Mood::parse(&n).ok_or(format!("нет настроения «{n}»"))?;
            (actor()?, Action::Mood { mood: m })
        }
        "look_at" => (actor()?, Action::LookAt { target: s("target").ok_or("нужно target")? }),
        "turn" => (actor()?, Action::Face { yaw: f("yaw").ok_or("нужно yaw")? }),
        "teleport" => {
            let (x, y, z) = v3("position").ok_or("нужно position [x, y, z]")?;
            (actor()?, Action::MoveTo { x, y, z, duration: 0.05 })
        }
        "camera" => {
            let mode = s("mode").unwrap_or_else(|| "follow".into());
            let action = match mode.as_str() {
                "follow" => Action::Follow { actor: s("actor") },
                "view" => Action::Cut { view: s("view").ok_or("нужно view")? },
                "shot" => Action::Shot {
                    target: v3("target").ok_or("нужно target [x, y, z]")?,
                    direction: v3("direction").ok_or("нужно direction [x, y, z]")?,
                    distance: f("distance").ok_or("нужно distance")?,
                    fov: f("fov"),
                    duration: f("seconds").unwrap_or(1.5).max(0.05),
                },
                m => return Err(format!("mode «{m}»: follow, view или shot")),
            };
            ("camera".into(), action)
        }
        _ => return Err(format!("нет инструмента «{name}»")),
    })
}

fn tools() -> Value {
    let actor = json!({"type": "string", "description": "Character name, e.g. \"aleksey\" or \"cube\" (see get_state)"});
    let tool = |name: &str, desc: &str, props: Value, req: &[&str]| {
        json!({"name": name, "description": desc,
               "inputSchema": {"type": "object", "properties": props, "required": req}})
    };
    json!([
        tool("get_state", "Scene state: characters (position, seat, busy_for seconds left of queued actions, who is controlled by the human), seats and who occupies them, named points, camera views, gestures, moods.", json!({}), &[]),
        tool("walk_to", "Walk a character to a named point, a seat's approach spot, another character, or coordinates (x, z). Finds a path around walls and furniture, goes through the RV door. Actions of one character queue up; returns starts_in/ends_in seconds.",
             json!({"actor": actor, "to": {"type": "string", "description": "Point/seat/character name, e.g. \"campfire\", \"door_outside\", \"desk_chair\", \"aleksey\""}, "x": {"type": "number"}, "z": {"type": "number"}}), &["actor"]),
        tool("sit", "Walk to a seat and sit down (campfire benches, desk chair, driver seat, sofa...). Stands up first if sitting elsewhere.", json!({"actor": actor, "seat": {"type": "string"}}), &["actor", "seat"]),
        tool("stand_up", "Stand up from the current seat.", json!({"actor": actor}), &["actor"]),
        tool("say", "Show a speech bubble over the character. Duration defaults to 3 s.", json!({"actor": actor, "text": {"type": "string"}, "seconds": {"type": "number"}}), &["actor", "text"]),
        tool("gesture", "Play a gesture: Wave, Shrug, Nod, Point, Celebrate, Think, PushAside, Stretch.", json!({"actor": actor, "name": {"type": "string"}, "seconds": {"type": "number"}}), &["actor", "name"]),
        tool("set_mood", "Set mood: Neutral, Happy, Sad, Thinking, Surprised, Angry (posture for people, glow color for the cube).", json!({"actor": actor, "mood": {"type": "string"}}), &["actor", "mood"]),
        tool("look_at", "Turn the character to face another character, a point or a seat.", json!({"actor": actor, "target": {"type": "string"}}), &["actor", "target"]),
        tool("turn", "Turn the character to a yaw in degrees (0 = +Z, 90 = +X).", json!({"actor": actor, "yaw": {"type": "number"}}), &["actor", "yaw"]),
        tool("teleport", "Move a character instantly to [x, y, z].", json!({"actor": actor, "position": {"type": "array", "items": {"type": "number"}}}), &["actor", "position"]),
        tool("camera", "Control the camera. mode=follow (behind a character, default the human's), mode=view (cut to a named view from get_state), mode=shot (move smoothly to look at target from direction at distance over seconds).",
             json!({"mode": {"type": "string", "enum": ["follow", "view", "shot"]}, "actor": actor, "view": {"type": "string"},
                    "target": {"type": "array", "items": {"type": "number"}}, "direction": {"type": "array", "items": {"type": "number"}},
                    "distance": {"type": "number"}, "fov": {"type": "number"}, "seconds": {"type": "number"}}), &["mode"]),
        tool("wait", "Wait some seconds (max 30) — for timing between characters.", json!({"seconds": {"type": "number"}}), &["seconds"]),
        tool("wait_idle", "Wait until a character (or everyone) finishes queued actions (max 60 s).", json!({"actor": actor}), &[]),
        tool("run_script", "Run a Rhai script that stages a scene with the same commands: walk(a, to), sit(a, seat), stand(a), say(a, text[, secs]), gesture(a, name), mood(a, name), look_at(a, target), turn(a, yaw), cut(view), follow(a), shot([x,y,z], [dx,dy,dz], dist, secs), wait(secs), wait_idle(a), wait_all(), state(), print(x). Commands of one character queue; use wait/wait_idle to sync characters. Returns output when done or after wait_seconds (default 25) with an id to poll.",
             json!({"code": {"type": "string"}, "wait_seconds": {"type": "number"}}), &["code"]),
        tool("script_status", "Status and output of a running/finished script.", json!({"id": {"type": "integer"}}), &["id"]),
        tool("stop_scripts", "Stop all running scripts (queued character actions still finish).", json!({}), &[]),
    ])
}

fn call_tool(bridge: &Bridge, scripts: &Scripts, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "get_state" => bridge.state(),
        "wait" => {
            let s = args.get("seconds").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 30.0);
            std::thread::sleep(Duration::from_secs_f64(s));
            Ok(json!({"ok": true, "waited": s}))
        }
        "wait_idle" => {
            let actor = args.get("actor").and_then(Value::as_str);
            bridge.wait_idle(actor, 60.0, &|| false)
        }
        "run_script" => {
            let code = args.get("code").and_then(Value::as_str).ok_or("нужно code")?;
            let wait = args.get("wait_seconds").and_then(Value::as_f64).unwrap_or(25.0).clamp(0.0, 55.0);
            Ok(scripts.run(bridge.clone(), code.to_string(), Duration::from_secs_f64(wait)))
        }
        "script_status" => {
            let id = args.get("id").and_then(Value::as_u64).ok_or("нужно id")?;
            scripts.status(id).ok_or_else(|| format!("нет скрипта {id}"))
        }
        "stop_scripts" => Ok(json!({"stopped": scripts.stop_all()})),
        _ => {
            let (actor, action) = tool_action(name, args)?;
            bridge.act(&actor, action)
        }
    }
}

fn rpc(bridge: &Bridge, scripts: &Scripts, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let id = id?; // уведомление — без ответа
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18");
            let known = ["2025-06-18", "2025-03-26", "2024-11-05"];
            let v = if known.contains(&asked) { asked } else { "2025-06-18" };
            Ok(json!({
                "protocolVersion": v,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "ronreel", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Live 3D scene (an RV by a river). Call get_state first to learn characters, seats, points and views. Commands per character queue up; use wait/wait_idle or run_script to stage a scene.",
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let (text, is_error) = match call_tool(bridge, scripts, name, &args) {
                Ok(v) => (v.to_string(), false),
                Err(e) => (e, true),
            };
            Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
        }
        m => Err(json!({"code": -32601, "message": format!("метод «{m}» не поддерживается")})),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

/// Запустить сервер в фоне. Возвращает адрес.
/// Скрипты общие с панелью в окне игры: «Стоп» там останавливает и их.
pub fn start(bridge: Bridge, scripts: Scripts, port: u16) -> Result<String, String> {
    let addr = format!("127.0.0.1:{port}");
    // После перезапуска на другой карте порт может освободиться не сразу.
    let mut tries = 0;
    let server = loop {
        match tiny_http::Server::http(&addr) {
            Ok(s) => break s,
            Err(_) if tries < 30 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(e) => return Err(format!("MCP: не открыть {addr}: {e}")),
        }
    };
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let bridge = bridge.clone();
            let scripts = scripts.clone();
            std::thread::spawn(move || {
                let json_header = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
                if req.url().split('?').next() != Some("/mcp") {
                    let _ = req.respond(tiny_http::Response::from_string("not found").with_status_code(404));
                    return;
                }
                if *req.method() != tiny_http::Method::Post {
                    let allow = tiny_http::Header::from_bytes(&b"Allow"[..], &b"POST"[..]).unwrap();
                    let _ = req.respond(tiny_http::Response::empty(405).with_header(allow));
                    return;
                }
                let mut body = String::new();
                let _ = req.as_reader().read_to_string(&mut body);
                let msg: Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(e) => {
                        let err = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}});
                        let _ = req.respond(tiny_http::Response::from_string(err.to_string()).with_header(json_header).with_status_code(400));
                        return;
                    }
                };
                let out = match &msg {
                    Value::Array(batch) => {
                        let r: Vec<Value> = batch.iter().filter_map(|m| rpc(&bridge, &scripts, m)).collect();
                        (!r.is_empty()).then(|| Value::Array(r))
                    }
                    m => rpc(&bridge, &scripts, m),
                };
                let _ = match out {
                    Some(v) => req.respond(tiny_http::Response::from_string(v.to_string()).with_header(json_header)),
                    None => req.respond(tiny_http::Response::empty(202)),
                };
            });
        }
    });
    Ok(format!("http://{addr}/mcp"))
}

