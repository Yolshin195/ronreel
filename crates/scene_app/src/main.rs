//! Проигрыватель сценария на Bevy.
//!
//! `cargo run --release -- assets/scenarios/first.ron`
//! Пробел — пауза, R — заново.

mod actions;
mod alive;
mod frame;
mod gif;
mod humanoid;
mod models;
mod outline;
mod look;
mod record;
mod player;
mod scene;
mod shots;
mod sky;

use bevy::prelude::*;

/// Папка assets в корне репозитория (путь вшивается при сборке).
/// Можно переопределить переменной окружения SCENE_ASSETS.
fn assets_dir() -> String {
    std::env::var("SCENE_ASSETS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_string())
}

fn main() {
    let assets = assets_dir();
    let scenario_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| format!("{assets}/scenarios/first.ron"));

    let scenario = match scene_core::Scenario::load(&scenario_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ошибка сценария: {e}");
            std::process::exit(1);
        }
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
        let mut r = bevy::window::WindowResolution::default();
        r.set(w, h);
        r
    };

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
        .insert_resource(frame::FrameAspect { width: frame_w, height: frame_h, preview: !recording })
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
        .add_systems(First, (frame::fit_to_monitor, frame::lock_aspect, frame::letterbox).chain())
        .run();
}
