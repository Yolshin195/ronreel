//! Телефон для MCP-сервера: список инструментов и их выполнение. Сам сервер
//! живёт в другом месте и только пересылает: `tools()` добавляет в свой
//! `tools/list`, `call()` зовёт на `tools/call`.
//!
//! ```ignore
//! let (link, inbox) = phone::tools::link();
//! app.insert_resource(inbox);
//! // в потоке запроса: Some(ответ), если инструмент наш
//! if let Some(r) = phone::tools::call(&link, "claude", name, args) { … }
//! ```
//!
//! Запрос ждёт ответа в своём потоке, игра отвечает в `Update`. Картинка
//! приходит в поле `_image_jpeg` (base64).

use bevy::prelude::*;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{voice, CamMode, CamOp, Camcorder, Cue, Line, ShotSize};

/// Просьба из другого потока.
enum Ask {
    Do(String, CamOp),
    Say(Line),
    Status,
    Picture,
}

struct Request(Ask, Sender<Result<Value, String>>);

/// Конец для сервера: можно размножать по потокам.
#[derive(Clone)]
pub struct Link(Sender<Request>);

/// Конец для игры.
#[derive(Resource)]
pub struct Inbox(Mutex<Receiver<Request>>);

pub fn link() -> (Link, Inbox) {
    let (tx, rx) = channel();
    (Link(tx), Inbox(Mutex::new(rx)))
}

pub(crate) fn inbox(inbox: Option<Res<Inbox>>, mut cam: ResMut<Camcorder>) {
    let Some(inbox) = inbox else { return };
    let Ok(rx) = inbox.0.lock() else { return };
    while let Ok(Request(ask, reply)) = rx.try_recv() {
        let r = match ask {
            Ask::Do(who, op) => {
                cam.push(who, op);
                Ok(json!({"ok": true}))
            }
            Ask::Say(l) => {
                let seconds = l.clip.as_ref().map(|c| c.seconds());
                let v = json!({"ok": true, "seconds": seconds, "voiced": seconds.is_some(), "waits_for_pause": l.after_pause});
                cam.cue(Cue::Say(l));
                Ok(v)
            }
            Ask::Status => Ok(cam.status()),
            Ask::Picture => {
                cam.picture(reply);
                continue;
            }
        };
        let _ = reply.send(r);
    }
}

impl Link {
    fn ask(&self, a: Ask) -> Result<Value, String> {
        let (tx, rx) = channel();
        self.0.send(Request(a, tx)).map_err(|_| "игра закрыта".to_string())?;
        rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "игра не отвечает".to_string())?
    }

    /// Готовая реплика: её слышно, и она попадает в ролик с субтитрами.
    pub fn say(&self, line: Line) -> Result<Value, String> {
        self.ask(Ask::Say(line))
    }

    pub fn status(&self) -> Result<Value, String> {
        self.ask(Ask::Status)
    }

    /// Команды подряд, потом состояние; ошибка телефона — ошибка инструмента.
    fn act(&self, who: &str, ops: Vec<CamOp>) -> Result<Value, String> {
        for op in ops {
            self.ask(Ask::Do(who.into(), op))?;
        }
        std::thread::sleep(Duration::from_millis(150)); // команда доходит за кадр-другой
        let v = self.status()?;
        match v["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(v),
        }
    }

    /// Дождаться, пока состояние не станет нужным.
    fn wait(&self, seconds: f64, done: impl Fn(&Value) -> bool) -> Result<Value, String> {
        let t = Instant::now();
        loop {
            let v = self.status()?;
            if let Some(e) = v["error"].as_str() {
                return Err(e.into());
            }
            if done(&v) || t.elapsed().as_secs_f64() > seconds {
                return Ok(v);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Инструменты для `tools/list`.
pub fn tools() -> Vec<Value> {
    let tool = |name: &str, desc: &str, props: Value, req: &[&str]| {
        json!({"name": name, "description": desc,
               "inputSchema": {"type": "object", "properties": props, "required": req}})
    };
    vec![
        tool("phone_status", "The phone that films vertical 9:16 clips and takes photos: phase, seconds, microphone, whether the human is speaking right now, who holds it, position, aim, characters in the world, last clip.", json!({}), &[]),
        tool("phone_take", "Pick the phone up from its tripod (stand within 1.8 m: walk to its x, z from phone_status) or take it out of your pocket. Then you film where you face.", json!({}), &[]),
        tool("phone_pocket", "Put the phone you hold into your pocket.", json!({}), &[]),
        tool("phone_place", "Put the phone you hold on its tripod right in front of you.", json!({}), &[]),
        tool("phone_aim", "Choose the shot. Every field is optional. target: a character, \"both\" (everyone nearby), or \"x, y, z\". mode: still (fixed), track (turns after the target), fly (floats in front of the target). size: close, medium, wide. lens: back, or front (a selfie when the phone is in the hand). Moves are smooth, fine while recording. Check with phone_look.",
             json!({"target": {"type": "string"}, "mode": {"type": "string", "enum": CamMode::NAMES}, "size": {"type": "string", "enum": ShotSize::NAMES}, "lens": {"type": "string", "enum": ["back", "front"]}}), &[]),
        tool("phone_look", "See through the phone's lens: returns the current picture, saves nothing.", json!({}), &[]),
        tool("phone_photo", "Take a photo: a full-size JPEG on the human's computer. Works during recording too. Returns the path.", json!({}), &[]),
        tool("phone_hint", "Show the human a prompt in their window: what to say next. It is not in the clip. Empty text removes it.", json!({"text": {"type": "string"}}), &["text"]),
        tool("rec_start", "Turn on the human's microphone, count down, start recording. Returns when recording has started. Only when the human asked for it: it records their voice.",
             json!({"countdown": {"type": "number", "description": "Seconds, default 3"}}), &[]),
        tool("rec_stop", "Stop recording, turn the microphone off, build the MP4. Returns the file path in last_clip.", json!({}), &[]),
        tool("say", "Speak a line aloud: text-to-speech that the human hears and the clip records, with subtitles. 1-2 short sentences, in Russian. Making the voice takes a second or two, so prepare lines ahead: with after_pause=true the line waits until the human has spoken and gone quiet. You do not hear the human's words.",
             json!({"text": {"type": "string"},
                    "pronounce": {"type": "string", "description": "What the voice should read if it differs from the text, e.g. foreign names in Cyrillic: \"Клод\""},
                    "after_pause": {"type": "boolean", "description": "While recording: wait for the human to finish talking"}}), &["text"]),
    ]
}

/// Выполнить инструмент от имени героя `who`. `None` — инструмент не наш.
pub fn call(link: &Link, who: &str, name: &str, args: &Value) -> Option<Result<Value, String>> {
    let s = |k: &str| args.get(k).and_then(Value::as_str);
    Some(match name {
        "phone_status" => link.status(),
        "phone_take" => link.act(who, vec![CamOp::Take]),
        "phone_pocket" => link.act(who, vec![CamOp::Pocket]),
        "phone_place" => link.act(who, vec![CamOp::Place]),
        "phone_aim" => aim(args).and_then(|ops| link.act(who, ops)),
        "phone_look" => link.ask(Ask::Picture),
        "phone_photo" => link.status().and_then(|before| {
            link.act(who, vec![CamOp::Photo])?;
            let old = before["last_photo"].clone();
            let v = link.wait(20.0, |v| v["last_photo"] != old)?;
            Ok(json!({"path": v["last_photo"]}))
        }),
        "phone_hint" => link.act(who, vec![CamOp::Hint { text: s("text").unwrap_or_default().into() }]),
        "rec_start" => {
            let countdown = args.get("countdown").and_then(Value::as_f64).map(|x| x as f32);
            link.act(who, vec![CamOp::Start { countdown }]).and_then(|_| link.wait(50.0, |v| v["phase"] != "countdown"))
        }
        "rec_stop" => link.act(who, vec![CamOp::Stop]).and_then(|_| link.wait(55.0, |v| v["phase"] == "idle")),
        "say" => match s("text") {
            None => Err("нужно text".into()),
            Some(text) => voice::for_actor(who, s("pronounce").unwrap_or(text)).and_then(|clip| {
                link.ask(Ask::Say(Line {
                    actor: who.into(),
                    text: text.into(),
                    clip: clip.map(Arc::new),
                    after_pause: args.get("after_pause").and_then(Value::as_bool).unwrap_or(false),
                    seconds: None,
                }))
            }),
        },
        _ => return None,
    })
}

fn aim(args: &Value) -> Result<Vec<CamOp>, String> {
    let s = |k: &str| args.get(k).and_then(Value::as_str);
    let mut ops = vec![];
    if let Some(m) = s("mode") {
        ops.push(CamOp::Mode { mode: CamMode::parse(m).ok_or(format!("mode «{m}»: still, track или fly"))? });
    }
    if let Some(z) = s("size") {
        ops.push(CamOp::Size { size: ShotSize::parse(z).ok_or(format!("size «{z}»: close, medium или wide"))? });
    }
    match s("lens") {
        None => {}
        Some(l @ ("front" | "back")) => ops.push(CamOp::Lens { front: Some(l == "front") }),
        Some(l) => return Err(format!("lens «{l}»: front или back")),
    }
    if let Some(t) = s("target") {
        ops.push(CamOp::Aim { target: t.into() });
    }
    if ops.is_empty() { Err("нужно target, mode, size или lens".into()) } else { Ok(ops) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_tool_is_known() {
        let (link, inbox) = link();
        drop(inbox); // «игра закрыта» — ответ нашего инструмента, не None
        for t in tools() {
            let name = t["name"].as_str().unwrap();
            let r = call(&link, "claude", name, &json!({"text": "привет", "size": "close"}));
            assert!(r.is_some(), "{name}");
        }
        assert!(call(&link, "claude", "walk_to", &json!({})).is_none());
    }

    #[test]
    fn aim_reads_all_fields() {
        let ops = aim(&json!({"target": "both", "size": "wide", "lens": "front"})).unwrap();
        assert_eq!(ops, vec![CamOp::Size { size: ShotSize::Wide }, CamOp::Lens { front: Some(true) }, CamOp::Aim { target: "both".into() }]);
        assert!(aim(&json!({})).is_err());
        assert!(aim(&json!({"mode": "jump"})).is_err());
    }
}
