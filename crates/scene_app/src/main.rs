//! Проигрыватель сценария на Bevy.
//!
//! `cargo run --release -- assets/scenarios/camper_workday.ron`
//! Пробел — пауза, R — заново.

mod actions;
mod alive;
mod camcorder;
mod dusk;
mod editor;
mod frame;
mod gif;
mod guard;
mod humanoid;
mod launch;
mod live;
mod mcp;
mod models;
mod outline;
mod look;
mod record;
mod player;
mod scene;
mod script;
mod shots;
mod sky;
mod stage;
mod valley;
mod walk;
mod walk_phone;

use bevy::prelude::*;

/// Папка assets в корне репозитория (путь вшивается при сборке).
/// Можно переопределить переменной окружения SCENE_ASSETS.
fn assets_dir() -> String {
    std::env::var("SCENE_ASSETS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_string())
}

/// Параметры запуска: сценарий или живой режим `--play [сцена]`.
struct Args {
    scenario: Option<String>,
    play: Option<String>,
    /// Самому ходить по большой карте: `--walk [место]`.
    walk: Option<Option<String>>,
    player: Option<String>,
    vertical: bool,
    mcp_port: Option<u16>,
    script: Option<String>,
    /// Файл, открытый в панели при старте (`--edit scripts/evening.rhai`).
    edit: Option<String>,
    /// Чем говорит Claude (`--voice piper|mac|off|"команда {out}"`).
    voice: Option<String>,
    /// Какой микрофон пишет телефон (часть имени, `off` или `file:голос.wav`).
    mic: Option<String>,
    /// Звук из динамиков, без наушников: глушить микрофон, пока говорит Claude.
    speakers: bool,
    /// Ширина ролика (1080; 720, если компьютер не успевает).
    clip_width: u32,
    /// Готовые реплики Claude для ролика: `--lines файл.txt`.
    lines: Option<String>,
    /// Лёгкая картинка (`--safe`) или только стоянка на минуту (`--small`).
    light: guard::Light,
}

fn parse_args() -> Args {
    let mut a = Args { scenario: None, play: None, walk: None, player: None, vertical: false, mcp_port: Some(8765), script: None, edit: None,
        voice: std::env::var("SCENE_VOICE").ok(), mic: std::env::var("SCENE_MIC").ok(), speakers: false, clip_width: 1080, lines: None, light: guard::Light::Full };
    if let Some(p) = std::env::var("SCENE_MCP_PORT").ok().and_then(|p| p.parse().ok()) {
        a.mcp_port = Some(p);
    }
    let mut it = std::env::args().skip(1).peekable();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--play" => {
                let scene = match it.peek() {
                    Some(n) if !n.starts_with("--") => it.next().unwrap(),
                    _ => "camper".to_string(),
                };
                a.play = Some(scene);
            }
            "--walk" => {
                a.walk = Some(it.next_if(|n| !n.starts_with("--")));
            }
            "--player" => a.player = it.next(),
            "--vertical" => a.vertical = true,
            "--port" => a.mcp_port = it.next().and_then(|p| p.parse().ok()),
            "--no-mcp" => a.mcp_port = None,
            "--script" => a.script = it.next(),
            "--edit" => a.edit = it.next(),
            "--voice" => a.voice = it.next(),
            "--mic" => a.mic = it.next(),
            "--speakers" => a.speakers = true,
            "--clip" => a.clip_width = it.next().and_then(|p| p.parse().ok()).unwrap_or(1080),
            "--lines" => a.lines = it.next(),
            "--safe" => a.light = guard::Light::Safe,
            "--small" => a.light = guard::Light::Small,
            _ => a.scenario = Some(x),
        }
    }
    a
}

fn main() {
    let assets = assets_dir();
    let args = parse_args();
    // Сценарий с героями на большой карте играют её живые персонажи.
    let valley = |path: &str| scene_core::Scenario::load(path).ok().filter(scene_core::Scenario::in_valley);
    let staged = args.scenario.as_deref().or(args.walk.as_ref().and_then(|w| w.as_deref()).filter(|w| w.ends_with(".ron"))).and_then(valley);
    if args.walk.is_some() || staged.is_some() {
        let start = args.walk.flatten().filter(|w| !w.ends_with(".ron"));
        let mut mic = args.mic;
        let video = std::env::var("SCENE_VIDEO").ok().map(std::path::PathBuf::from);
        let show = match (staged, args.script) {
            (Some(s), _) => {
                let errors = s.validate();
                if !errors.is_empty() {
                    errors.iter().for_each(|e| eprintln!("ошибка: {e}"));
                    std::process::exit(2);
                }
                // реплики героя — субтитры; свой голос можно дать: `--mic`
                mic = mic.or(Some("off".into()));
                Some(stage::Show::Scenario(Box::new(s), video))
            }
            (None, Some(path)) => match std::fs::read_to_string(&path) {
                Ok(code) => Some(stage::Show::Script(code)),
                Err(e) => {
                    eprintln!("скрипт {path}: {e}");
                    std::process::exit(1);
                }
            },
            _ => None,
        };
        match scene_core::SceneDef::load(&scene_core::set::scene_path(std::path::Path::new(&assets), "dusk")) {
            Ok(def) => {
                let phone = walk_phone::options(&assets, args.voice, mic, args.speakers, args.clip_width, args.lines);
                return walk::run(assets, def, start, phone, args.mcp_port, show, args.light);
            }
            Err(e) => {
                eprintln!("ошибка сцены: {e}");
                std::process::exit(1);
            }
        }
    }
    let scenario_path = args.scenario.clone().unwrap_or_else(|| format!("{assets}/scenarios/camper_workday.ron"));

    let scenario = match &args.play {
        // Живой режим: пустой сценарий, команды приходят на ходу.
        Some(scene) => scene_core::Scenario {
            title: format!("Прогулка: {scene}"),
            format: if args.vertical { scene_core::Format::Vertical } else { scene_core::Format::Landscape },
            scene: scene.clone(),
            cover: None,
            actors: vec![],
            steps: vec![],
        },
        None => match scene_core::Scenario::load(&scenario_path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ошибка сценария: {e}");
                std::process::exit(1);
            }
        },
    };
    let assets_path = std::path::PathBuf::from(&assets);
    let scene_file = scene_core::set::scene_path(&assets_path, &scenario.scene);
    let scene_def = match scene_core::SceneDef::load(&scene_file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ошибка сцены: {e}");
            std::process::exit(1);
        }
    };
    // Команды высокого уровня (WalkTo, Sit, LookAt) — в пути и посадки,
    // тем же режиссёром, что в живом режиме.
    let mut scenario = scenario;
    if args.play.is_some() {
        scenario.actors = scene_def.actors.keys().cloned().collect();
    } else {
        scenario = match scene_core::director::Director::expand(&scenario, &scene_def) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ошибка: {e}");
                std::process::exit(2);
            }
        };
    }
    let mut errors: Vec<String> = scenario.validate().iter().map(|e| e.to_string()).collect();
    errors.extend(scene_def.validate());
    errors.extend(scenario.validate_with_scene(&scene_def).iter().map(|e| e.message.clone()));
    if !errors.is_empty() {
        for e in &errors {
            eprintln!("ошибка: {e}");
        }
        std::process::exit(2);
    }
    let mut scene_def = scene_def;
    scene_def.apply_palette();
    let missing_models = scene_def.missing_models(&assets_path);
    if !missing_models.is_empty() {
        eprintln!("нет моделей в assets/models (рисую заглушки): {}", missing_models.join(", "));
    }

    // Размер окна. При записи (кадры, GIF, видео, обложка) окно ровно в
    // размер выходного кадра. В предпросмотре окно растягивается, а кадр
    // масштабируется с сохранением пропорций (см. frame.rs).
    let (frame_w, frame_h) = scenario.format.resolution();
    let shots = shots::Shots::from_env();
    let recorder = record::Recorder::from_env(&scenario);
    let recording = shots.is_some() || recorder.is_some();
    let resolution = if recording {
        let scale = recorder
            .as_ref()
            .and_then(|r| r.window_width())
            .map(|w| w as f32 / frame_w as f32)
            .unwrap_or(1.0);
        let w = (frame_w as f32 * scale).round() as u32;
        let h = (frame_h as f32 * scale).round() as u32;
        bevy::window::WindowResolution::new(w, h).with_scale_factor_override(1.0)
    } else {
        // По умолчанию вертикальное окно размером с телефон (как iPhone
        // Mirroring), горизонтальное — 1280x720. SCENE_WINDOW=ШxВ — свой размер
        // в логических точках. Если окно выше экрана, при старте оно уменьшится.
        let (w, h) = std::env::var("SCENE_WINDOW")
            .ok()
            .and_then(|s| {
                let (w, h) = s.split_once('x')?;
                Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
            })
            .unwrap_or(if frame_h > frame_w {
                (900.0 * frame_w as f32 / frame_h as f32, 900.0)
            } else {
                (1280.0, 1280.0 * frame_h as f32 / frame_w as f32)
            });
        // В живом режиме слева ещё панель сценариев.
        let panel = if args.play.is_some() { editor::PANEL_WIDTH } else { 0.0 };
        let mut r = bevy::window::WindowResolution::default();
        r.set(w + panel, h);
        r
    };

    // Живой режим: игрок, режиссёр, MCP-сервер.
    let (live, inbox, link) = match &args.play {
        Some(_) => {
            let director = scene_core::director::Director::new(&scene_def, scenario.format);
            let player = args
                .player
                .clone()
                .or_else(|| scene_def.actors.iter().find(|(_, a)| a.rig.is_some()).map(|(n, _)| n.clone()))
                .or_else(|| scene_def.actors.keys().next().cloned())
                .unwrap_or_default();
            match camcorder::voice::Engine::pick(args.voice.as_deref()) {
                Ok(engine) => {
                    println!("Голос Claude: {}", engine.title());
                    camcorder::voice::configure(camcorder::voice::Settings { engine, human: player.clone() });
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(2);
                }
            }
            let (tx, rx) = std::sync::mpsc::channel();
            // Одни и те же скрипты у MCP, панели и --script.
            let scripts = script::Scripts::default();
            // Скрипт Rhai при запуске (например, сценка для стрима).
            if let Some(path) = &args.script {
                match std::fs::read_to_string(path) {
                    Ok(code) => {
                        let bridge = mcp::Bridge { tx: tx.clone() };
                        let scripts = scripts.clone();
                        std::thread::spawn(move || {
                            // дать окну открыться и моделям загрузиться
                            std::thread::sleep(std::time::Duration::from_secs(4));
                            scripts.run(bridge, code, std::time::Duration::ZERO);
                        });
                    }
                    Err(e) => eprintln!("скрипт {path}: {e}"),
                }
            }
            let link = editor::LiveLink { tx: tx.clone(), scripts: scripts.clone() };
            let url = args.mcp_port.and_then(|port| match mcp::start(mcp::Bridge { tx }, scripts.clone(), port) {
                Ok(u) => {
                    println!("MCP-сервер: {u}");
                    Some(u)
                }
                Err(e) => {
                    eprintln!("{e}");
                    None
                }
            });
            (Some(live::Live::new(director, player, url)), Some(live::Inbox(std::sync::Mutex::new(rx))), Some(link))
        }
        None => (None, None, None),
    };

    let world = scene_def.world.clone();
    let mut app = App::new();
    if let Some(shots) = shots {
        app.insert_resource(shots);
    }
    if let Some(rec) = recorder {
        app.insert_resource(rec);
    }
    app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: format!("Сцена: {}", scenario.title),
                        resolution,
                        resizable: !recording,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: assets,
                    ..default()
                }),
        )
        // Поля вокруг кадра чёрные; фон сцены рисует камера кадра.
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(frame::FrameAspect { width: frame_w, height: frame_h, preview: !recording, lock: args.play.is_none() })
        .insert_resource(GlobalAmbientLight {
            color: scene_def.look.ambient_color.as_ref().map(|c| scene::srgb(c.rgb())).unwrap_or(Color::WHITE),
            brightness: scene_def.ambient,
            ..default()
        })
        .insert_resource(UiScale(1.0))
        .insert_resource(look::shadow_map())
        .insert_resource(models::ModelLibrary::scan(&assets_path))
        .insert_resource(outline::Outline {
            width: scene_def.look.outline.as_ref().map(|o| o.width).unwrap_or(0.0),
            color: scene::srgb(
                scene_def
                    .look
                    .outline
                    .as_ref()
                    .and_then(|o| o.color.as_ref().map(|c| c.rgb()))
                    .unwrap_or(scene_core::look::OutlineDef::DEFAULT_COLOR),
            ),
            material: None,
        })
        .insert_resource(scene::Layout::new(
            scenario.format.is_vertical(),
            scene_def
                .actors
                .get("aleksey")
                .map(|a| scene::v3(*a.spawn.get(scenario.format)))
                .unwrap_or(Vec3::ZERO),
        ))
        .insert_resource(scene::SceneSpec {
            format: scenario.format,
            missing_models: missing_models.into_iter().collect(),
            def: scene_def,
        })
        .add_plugins(player::ScenarioPlugin { scenario })
        .add_systems(PreStartup, models::preload)
        .add_systems(Update, (models::fit_models, models::debug_hide, models::glass_unlit))
        .add_systems(PostUpdate, outline::add_outlines)
        .add_systems(PostUpdate, sky::follow_camera.before(TransformSystems::Propagate))
        .add_systems(PostUpdate, (shots::take_shots, record::record))
        .add_systems(First, (frame::fit_to_monitor, frame::lock_aspect, frame::letterbox).chain());
    if let Some(world) = world {
        app.add_plugins(dusk::DuskPlugin { world });
    }
    if let Some(live) = live {
        let root = assets_path.canonicalize().unwrap_or_else(|_| assets_path.clone());
        app.insert_resource(live).add_plugins(live::LivePlugin).add_plugins(camcorder::CamcorderPlugin(camcorder::Options {
            // Рядом с assets: ronreel/out/clips.
            out: root.parent().unwrap_or(&root).join("out").join("clips"),
            mic: args.mic.clone().unwrap_or_default(),
            speakers: args.speakers,
            width: args.clip_width,
            steps: std::env::var("SCENE_CLOCK").is_ok_and(|c| c == "steps"),
        }));
        if let Some(inbox) = inbox {
            app.insert_resource(inbox);
        }
        if let (Some(link), Some(scene), false) = (link, &args.play, std::env::var("SCENE_NO_PANEL").is_ok()) {
            app.insert_resource(link)
                .insert_resource({
                    let mut ed = editor::Editor::new(assets_path.clone(), scene.clone(), args.edit.clone());
                    // При смене карты из панели — тот же порт MCP.
                    ed.keep_args = match args.mcp_port {
                        Some(p) => vec!["--port".into(), p.to_string()],
                        None => vec!["--no-mcp".into()],
                    };
                    for (flag, v) in [("--voice", &args.voice), ("--mic", &args.mic)] {
                        if let Some(v) = v {
                            ed.keep_args.extend([flag.to_string(), v.clone()]);
                        }
                    }
                    if args.speakers {
                        ed.keep_args.push("--speakers".into());
                    }
                    ed.keep_args.extend(["--clip".into(), args.clip_width.to_string()]);
                    ed
                })
                .add_plugins(editor::EditorPlugin);
        }
    }
    app.run();
}
