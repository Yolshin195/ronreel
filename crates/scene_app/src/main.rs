//! Проигрыватель сценария на Bevy.
//!
//! `cargo run -p scene_app --release -- assets/scenarios/first.ron`
//! Пробел — пауза, R — заново.

mod actions;
mod player;
mod scene;
mod shots;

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
    let missing_models = scene_def.missing_models(&assets_path);
    if !missing_models.is_empty() {
        eprintln!("нет моделей в assets/models (рисую заглушки): {}", missing_models.join(", "));
    }

    // Размер окна. В режиме кадров (SCENE_SHOTS) окно ровно в размер
    // кадра из сценария, иначе — уменьшенный предпросмотр того же кадра.
    let (frame_w, frame_h) = scenario.format.resolution();
    let shots = shots::Shots::from_env();
    let scale = if shots.is_some() {
        1.0
    } else {
        std::env::var("SCENE_PREVIEW_SCALE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| (960.0 / frame_h as f32).min(1280.0 / frame_w as f32).min(1.0))
    };
    let win_w = (frame_w as f32 * scale).round() as u32;
    let win_h = (frame_h as f32 * scale).round() as u32;
    // Интерфейс рассчитан на кадр с короткой стороной 720 px.
    let ui_scale = win_w.min(win_h) as f32 / 720.0;

    let mut app = App::new();
    if let Some(shots) = shots {
        app.insert_resource(shots);
    }
    app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: format!("Сцена: {}", scenario.title),
                        resolution: bevy::window::WindowResolution::new(win_w, win_h)
                            .with_scale_factor_override(1.0),
                        resizable: false,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: assets,
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(
            scene_def.background.0,
            scene_def.background.1,
            scene_def.background.2,
        )))
        .insert_resource(GlobalAmbientLight {
            color: Color::WHITE,
            brightness: scene_def.ambient,
            ..default()
        })
        .insert_resource(UiScale(ui_scale))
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
        .add_systems(PostUpdate, shots::take_shots)
        .run();
}
