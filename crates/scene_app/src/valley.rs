//! Claude на большой карте через MCP: `cargo run --release -- --walk`, потом
//! `claude mcp add --transport http ronreel http://127.0.0.1:8765/mcp`.
//!
//! Сервер общий с живым режимом (`mcp.rs`), голос — тот же, что у камеры.
//! Здесь только слова: инструмент → просьба персонажу ([`companion::mind`]).
//! Ещё здесь его глаза: вторая камера, которая включается на один снимок.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use companion::mind::{Answer, Inbox, Order, Request};
use companion::Lantern;
use home_walk::figure::OWN_BODY;
use home_walk::Walker;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use phone::{voice, Line};
use crate::mcp::Host;
use crate::walk::Def;

/// Имя персонажа для голоса.
const NAME: &str = "claude";

pub struct ValleyMcp {
    pub port: Option<u16>,
}

impl Plugin for ValleyMcp {
    fn build(&self, app: &mut App) {
        let (tx, rx) = channel();
        let (look, looks) = channel();
        app.insert_resource(Inbox(Mutex::new(rx)))
            .insert_resource(Asked(Mutex::new(looks)))
            .add_systems(Startup, open_eyes)
            .add_systems(PostUpdate, see.after(home_walk::walk::hold_seated).before(TransformSystems::Propagate));
        let Some(port) = self.port else { return };
        let (phone, inbox) = phone::tools::link();
        app.insert_resource(inbox);
        match crate::mcp::serve(Arc::new(Valley { orders: Mutex::new(tx), look: Mutex::new(look), phone: Mutex::new(phone) }), port) {
            Ok(url) => println!("MCP-сервер: {url}\nПозвать Claude: claude mcp add --transport http ronreel {url}"),
            Err(e) => eprintln!("{e}"),
        }
    }
}

struct Valley {
    orders: Mutex<Sender<Request>>,
    look: Mutex<Sender<Sender<Answer>>>,
    /// Телефон снимает и пишет реплики: они звучат и в мире, и в ролике.
    phone: Mutex<phone::tools::Link>,
}

const ABOUT: &str = "You are Claude, a character in a 3D valley at dusk: a traveller in a terracotta coat with a camp lantern for a head. \
The human walks in the same world from the game window (people: \"player\"). You are a full player with the same body and abilities: you walk around obstacles, sit on seats, ride in the bus as a passenger, talk. \
Call look_around first: it gives people, seats, things, places and their names. Use see to look through your own eyes. \
When the human talks to you in this chat, answer inside the world: act, and speak with say (short lines in Russian, 1-2 sentences). They do not hear chat text while playing, and you do not hear their voice. \
Stay near them unless asked otherwise: follow(\"player\") keeps walking after them and boards the bus when they drive. \
A phone on a tripod by the campfire films vertical clips: sit in a chair next to the human, check the shot with phone_look, record with rec_start only when they ask; your say lines get into the clip.";

impl Host for Valley {
    fn about(&self) -> &'static str {
        ABOUT
    }

    fn tools(&self) -> Value {
        let tool = |name: &str, desc: &str, props: Value, req: &[&str]| json!({"name": name, "description": desc, "inputSchema": {"type": "object", "properties": props, "required": req}});
        let text = |d: &str| json!({"type": "string", "description": d});
        let wait = json!({"type": "number", "description": "How many seconds to wait for the arrival before answering (default 45, max 100). The walk goes on after that; check with status."});
        let mut all = json!([
            tool("look_around", "What is around you, in words: people and what they are doing, seats (free or taken), doors, things, homes and places, with distance and direction from where you look. Call it first and whenever things may have changed.", json!({}), &[]),
            tool("see", "A picture of what you see right now with your own eyes.", json!({}), &[]),
            tool("walk_to", "Walk to a person, place, seat, home or thing by name (\"player\", \"town\", \"campfire\", \"bus\", names from look_around) or to a point x, z on the map. Finds a way around trees, houses and furniture, uses the bus door. Answers when you have arrived or cannot get further.",
                 json!({"to": text("Name from look_around"), "x": {"type": "number"}, "z": {"type": "number"}, "wait_seconds": wait}), &[]),
            tool("follow", "Keep walking after a person until stop or another order. When they take the wheel, you take a passenger seat; when they get up, you get up too.", json!({"who": text("Default \"player\"")}), &[]),
            tool("stop", "Stop walking or following and stay here.", json!({}), &[]),
            tool("sit", "Walk to a free seat and sit down: by the campfire, on a camp chair, inside the bus. Ids are in look_around (seats), e.g. \"log\" or \"bus_glade.sofa\".", json!({"seat": text("Seat id or part of its label"), "wait_seconds": wait}), &["seat"]),
            tool("stand_up", "Stand up from the seat.", json!({}), &[]),
            tool("say", "Say a line aloud: a voice in the human's speakers and a caption over your head; your lantern glows brighter while you speak. Short lines, in Russian.",
                 json!({"text": text("What to say"), "pronounce": text("What the voice should read if it differs from the text, e.g. foreign names in Cyrillic"), "after_pause": json!({"type": "boolean", "description": "While a clip is being recorded: wait until the human has spoken and gone quiet"})}), &["text"]),
            tool("wave", "Wave your hand to the human.", json!({}), &[]),
            tool("look_at", "Turn to a person, place or thing and keep looking at it.", json!({"target": text("Name from look_around")}), &["target"]),
            tool("use", "Open or close the nearest door or awning: walks up to it first.", json!({"thing": text("\"door\" or \"awning\"; default the nearest")}), &[]),
            tool("jump_to", "Appear at a named place of the map at once (the human does the same with keys 1-5). Use only when walking would take too long or the human asks.", json!({"place": text("Place id from look_around")}), &["place"]),
            tool("status", "What you are doing now, metres left to walk, and how the last order ended.", json!({}), &[]),
            tool("wait", "Let some seconds pass (max 60).", json!({"seconds": {"type": "number"}}), &["seconds"]),
        ]);
        // телефон со своими инструментами; реплика общая, она уже есть выше
        let phone = phone::tools::tools().into_iter().filter(|t| t["name"] != "say");
        all.as_array_mut().expect("список").extend(phone);
        all
    }

    fn call(&self, name: &str, a: &Value) -> Answer {
        let s = |k: &str| a.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let f = |k: &str| a.get(k).and_then(Value::as_f64).map(|x| x as f32);
        let limit = f("wait_seconds").unwrap_or(45.0).clamp(0.0, 100.0);
        let need = |k: &str| s(k).ok_or(format!("нужно {k}"));
        match name {
            "look_around" => self.ask(Order::Look),
            "status" => self.ask(Order::Status),
            "see" => {
                let (tx, rx) = channel();
                self.look.lock().unwrap().send(tx).map_err(|_| "игра закрыта".to_string())?;
                rx.recv_timeout(Duration::from_secs(60)).map_err(|_| "картинка не пришла".to_string())?
            }
            "walk_to" => match (s("to"), f("x"), f("z")) {
                (Some(to), _, _) => self.finish(Order::WalkTo { to }, limit),
                (None, Some(x), Some(z)) => self.finish(Order::WalkAt { x, z }, limit),
                _ => Err("нужно to или x и z".into()),
            },
            "follow" => self.ask(Order::Follow { who: s("who").unwrap_or("player".into()) }),
            "stop" => self.ask(Order::Stop),
            "sit" => self.finish(Order::Sit { seat: need("seat")? }, limit),
            "stand_up" => self.ask(Order::Stand),
            "say" => self.say(need("text")?, s("pronounce"), a.get("after_pause").and_then(Value::as_bool).unwrap_or(false)),
            "wave" => self.ask(Order::Wave),
            "look_at" => self.ask(Order::LookAt { target: need("target")? }),
            "use" => self.finish(Order::Use { thing: s("thing").unwrap_or_default() }, limit),
            "jump_to" => self.ask(Order::Jump { place: need("place")? }),
            "wait" => {
                let t = f("seconds").unwrap_or(1.0).clamp(0.0, 60.0);
                std::thread::sleep(Duration::from_secs_f32(t));
                self.ask(Order::Status)
            }
            _ => {
                let link = self.phone.lock().unwrap().clone();
                phone::tools::call(&link, NAME, name, a).unwrap_or_else(|| Err(format!("нет инструмента «{name}»")))
            }
        }
    }
}

impl Valley {
    fn ask(&self, order: Order) -> Answer {
        let (reply, rx) = channel();
        self.orders.lock().unwrap().send(Request { order, reply }).map_err(|_| "игра закрыта".to_string())?;
        rx.recv_timeout(Duration::from_secs(20)).map_err(|_| "игра не ответила: окно свёрнуто или карта ещё грузится".to_string())?
    }

    /// Начать дело и дождаться, чем оно кончится.
    fn finish(&self, order: Order, limit: f32) -> Answer {
        let started = self.ask(order)?;
        let from = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            let st = self.ask(Order::Status)?;
            if st["busy"] == false {
                return Ok(json!({"result": st["last_result"], "doing": st["doing"], "seconds": from.elapsed().as_secs()}));
            }
            if from.elapsed().as_secs_f32() > limit {
                return Ok(json!({"still": st["doing"], "distance_left": st["distance_left"], "started": started["started"], "note": "иду дальше; спроси status"}));
            }
        }
    }

    /// Реплика. Голос готовится здесь, в потоке запроса: игра не ждёт. Звучит она
    /// через телефон, поэтому попадает и в ролик, если он пишется.
    fn say(&self, text: String, pronounce: Option<String>, after_pause: bool) -> Answer {
        let made = voice::for_actor(NAME, pronounce.as_deref().unwrap_or(&text));
        // не перебиваем самого себя
        let from = Instant::now();
        while from.elapsed() < Duration::from_secs(60) && self.ask(Order::Status)?["speaking"] == true {
            std::thread::sleep(Duration::from_millis(80));
        }
        let mut trouble = None;
        let clip = made.unwrap_or_else(|e| {
            trouble = Some(e);
            None
        });
        let clip = clip.map(Arc::new);
        let phone = self.phone.lock().unwrap().clone();
        let mut out = phone.say(Line { actor: NAME.into(), text: text.clone(), clip: clip.clone(), after_pause, seconds: None })?;
        if !after_pause {
            // подпись над головой; сколько читать глазами, если голоса нет
            let mut seconds = 1.6 + text.chars().count() as f32 * 0.065;
            let mut levels = vec![];
            if let Some(clip) = clip {
                seconds = clip.seconds() + 0.5;
                levels = (0..(clip.seconds() * 30.0) as usize).map(|i| clip.level_at(i as f32 / 30.0)).collect();
            }
            out = self.ask(Order::Say { text, seconds, levels })?;
        }
        if let Some(e) = trouble {
            out["voice_error"] = json!(e);
        }
        Ok(out)
    }
}

/// Просьбы «посмотреть» и снимок, который сейчас готовится.
#[derive(Resource)]
struct Asked(Mutex<Receiver<Sender<Answer>>>);

#[derive(Component)]
struct ClaudeEyes {
    image: Handle<Image>,
    waiting: Vec<Sender<Answer>>,
    /// Сколько кадров камера уже рисует.
    warm: u32,
    /// Шейдеры второй камеры собираются при первом взгляде.
    seen: bool,
}

const VIEW: UVec2 = UVec2::new(960, 540);

fn open_eyes(mut commands: Commands, def: Res<Def>, mut images: ResMut<Assets<Image>>) {
    let image = images.add(Image::new_target_texture(VIEW.x, VIEW.y, TextureFormat::Rgba8UnormSrgb, None));
    let eye = commands
        .spawn((
            Name::new("глаза Claude"),
            ClaudeEyes { image: image.clone(), waiting: vec![], warm: 0, seen: false },
            Camera3d::default(),
            Camera { order: -20, is_active: false, ..default() },
            RenderTarget::Image(ImageRenderTarget::from(image)),
            // человек от первого лица не видит своего тела, а Claude его видит
            RenderLayers::from_layers(&[0, OWN_BODY]),
            Projection::from(PerspectiveProjection { near: 0.05, fov: 68f32.to_radians(), ..default() }),
            Transform::default(),
        ))
        .id();
    crate::look::apply_to_camera(&mut commands, eye, &def.0.look, def.0.background);
}

fn see(
    mut commands: Commands,
    asked: Res<Asked>,
    ready: Res<dusk_walk::WalkReady>,
    me: Query<(&Transform, &Walker), (With<Lantern>, Without<ClaudeEyes>)>,
    mut eyes: Query<(&mut ClaudeEyes, &mut Camera, &mut Transform)>,
) {
    let Ok((mut e, mut cam, mut t)) = eyes.single_mut() else { return };
    e.waiting.extend(asked.0.lock().unwrap().try_iter());
    if e.waiting.is_empty() || !ready.0 {
        if cam.is_active {
            cam.is_active = false;
        }
        return;
    }
    let Ok((at, w)) = me.single() else { return };
    let look = Quat::from_euler(EulerRot::YXZ, w.yaw, w.pitch, 0.0);
    let up = if w.seat.is_some() { home_walk::player::EYE } else { 0.42 };
    // чуть впереди фонаря, чтобы не заглядывать себе в стекло
    t.translation = at.translation + Vec3::Y * up + Quat::from_rotation_y(w.yaw) * Vec3::NEG_Z * 0.34;
    t.rotation = look;
    cam.is_active = true;
    e.warm += 1;
    let need = if e.seen { 3 } else { 14 };
    if e.warm < need {
        return;
    }
    e.warm = 0;
    e.seen = true;
    let waiting = std::mem::take(&mut e.waiting);
    commands.spawn(Screenshot::image(e.image.clone())).observe(move |c: On<ScreenshotCaptured>| {
        let picture = crate::camcorder::jpeg(&c.image, 960, 540);
        for reply in &waiting {
            let _ = reply.send(picture.clone());
        }
    });
}
