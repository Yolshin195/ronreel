//! Прогулка по лагерю с двумя домами.
//!
//! `cargo run --release -p home_walk` — окно, WASD, мышь, E.
//! `cargo run --release -p home_walk -- place` — другое место: `assets/homes/place.ron`.

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use home_walk::*;

/// Папка assets в корне репозитория, как у проигрывателя.
fn assets_dir() -> String {
    if cfg!(target_arch = "wasm32") {
        return "assets".into();
    }
    std::env::var("SCENE_ASSETS").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_string())
}

fn main() {
    let mut app = App::new();
    let size = std::env::var("WALK_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    let mut window = Window { title: "Дома на колёсах".into(), resolution: size.unwrap_or((1280u32, 720u32)).into(), ..default() };
    if cfg!(target_arch = "wasm32") {
        window.canvas = Some("#walk".into());
        window.fit_canvas_to_parent = true;
        window.prevent_default_event_handling = true;
    }
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin { file_path: assets_dir(), meta_check: AssetMetaCheck::Never, ..default() })
            .set(WindowPlugin { primary_window: Some(window), ..default() }),
    )
    .add_plugins((
        HomePhysicsPlugin,
        PlayerPlugin,
        HomePlugin(CampSource { dir: "homes".into(), camp: std::env::args().nth(1).unwrap_or_else(|| "camp".into()) }),
        WalkPlugin,
        sky::SkyPlugin,
    ));
    // для чистых кадров подсказки можно спрятать
    if std::env::var("WALK_NO_HUD").is_err() {
        app.add_plugins(hud::HudPlugin { font: "fonts/DejaVuSans.ttf".into() });
    }
    if let Some(s) = shots::Shots::from_env() {
        app.insert_resource(s).add_systems(PostUpdate, shots::take.before(TransformSystems::Propagate));
    }
    app.run();
}
