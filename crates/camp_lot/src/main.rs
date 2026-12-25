//! Стоянка отдельно от большой карты: походить и проверить.
//!
//! `cargo run --release -p camp_lot`

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use bevy::window::PresentMode;
use camp_lot::vehicle::{nearest, Vehicle};
use camp_lot::CampLotPlugin;
use home_walk::home::{v, Spawned};
use home_walk::player::FLOAT;
use home_walk::*;

fn assets_dir() -> String {
    std::env::var("SCENE_ASSETS").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").to_string())
}

fn main() {
    let mut app = App::new();
    let size = std::env::var("WALK_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    // LOT_FREE_FPS=1 — без привязки к экрану, чтобы измерить предел
    let present_mode = if std::env::var("LOT_FREE_FPS").is_ok() { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync };
    let window = Window { title: "Стоянка домов на колёсах".into(), resolution: size.unwrap_or((1280u32, 720u32)).into(), present_mode, ..default() };
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin { file_path: assets_dir(), meta_check: AssetMetaCheck::Never, ..default() })
            .set(WindowPlugin { primary_window: Some(window), ..default() }),
    )
    .add_plugins((
        HomePhysicsPlugin,
        PlayerPlugin,
        HomePlugin(CampSource { dir: "homes".into(), camp: "lot".into() }),
        CampLotPlugin { at: Transform::default() },
        WalkPlugin,
        sky::SkyPlugin,
    ))
    .add_systems(Update, back);
    // LOT_CLEAN=1 — без подписей, для кадров
    if std::env::var("LOT_CLEAN").is_err() {
        app.add_plugins(hud::HudPlugin { font: "fonts/DejaVuSans.ttf".into() }).add_systems(Startup, corner).add_systems(Update, show);
    }
    if let Some(s) = shots::Shots::from_env() {
        app.insert_resource(s).add_systems(PostUpdate, shots::take.before(TransformSystems::Propagate));
    }
    app.run();
}

#[derive(Component)]
struct Corner;

fn corner(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn((
        Corner,
        Text::new(""),
        TextFont::from(server.load("fonts/DejaVuSans.ttf")).with_font_size(15.0),
        TextLayout::justify(Justify::Right),
        TextColor(Color::srgba(1.0, 0.95, 0.86, 0.9)),
        Node { position_type: PositionType::Absolute, right: px(16), top: px(42), ..default() },
    ));
}

/// В углу: чья машина рядом, что можно сделать и сколько кадров в секунду.
fn show(
    time: Res<Time<Real>>,
    mut acc: Local<(f32, u32, f32)>,
    player: Query<&Transform, With<Player>>,
    cars: Query<(Entity, &GlobalTransform, &Vehicle)>,
    loading: Res<home::Loading>,
    mut text: Query<&mut Text, With<Corner>>,
) {
    acc.0 += time.delta_secs();
    acc.1 += 1;
    if acc.0 < 0.5 {
        return;
    }
    acc.2 = acc.1 as f32 / acc.0;
    (acc.0, acc.1) = (0.0, 0);
    let (Ok(p), Ok(mut t)) = (player.single(), text.single_mut()) else { return };
    let mut s = String::new();
    if let Some((_, _, c)) = nearest(p.translation - Vec3::Y * FLOAT, cars.iter().map(|(e, g, _)| (e, g))).and_then(|e| cars.get(e).ok()) {
        s = format!("{}, {}\nU — {}\n", c.def.title, c.def.about, if c.bare { "вернуть съёмное" } else { "снять съёмное" });
    }
    debug!("кадров в секунду: {:.2}, моделей {}/{}", acc.2, loading.ready, loading.total);
    t.0 = format!("{s}R — в начало\n{:.0} кадров/с", acc.2);
}

/// R — вернуться в начало, если застрял.
fn back(
    keys: Res<ButtonInput<KeyCode>>,
    camp: Option<Res<Spawned>>,
    seated: Res<walk::Seated>,
    mut input: ResMut<PlayerInput>,
    mut player: Query<(&mut Transform, &mut avian3d::prelude::LinearVelocity), With<Player>>,
) {
    if keys.just_pressed(KeyCode::KeyR)
        && seated.0.is_none()
        && let (Some(c), Ok((mut p, mut vel))) = (camp, player.single_mut())
    {
        p.translation = v(c.0.spawn) + Vec3::Y * FLOAT;
        vel.0 = Vec3::ZERO;
        (input.yaw, input.pitch) = (c.0.spawn_yaw.to_radians(), 0.0);
    }
}
