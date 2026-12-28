//! `--walk [место]` — самому гулять по большой карте: `cargo run --release -- --walk`.
//! Мир, солнце и цвет кадра те же, что в роликах (сцена `dusk`), но вместо
//! сценария — герой, физика и клавиши.

use bevy::prelude::*;
use dusk_walk::hud::StateFont;
use dusk_walk::view::{View, WalkCamera};
use dusk_walk::DuskWalkPlugin;
use dusk_world::DuskWorldPlugin;
use home_walk::walk::Eyes;
use home_walk::{hud, CampSource, HomePhysicsPlugin, HomePlugin, PlayerPlugin, WalkPlugin};
use scene_core::set::Light as Lamp;
use scene_core::SceneDef;

use crate::guard::Light;
use crate::scene::{srgb, v3};

/// Середина стоянки, чуть выше земли карты (`CAMP` в `tools/world/layout.py`).
const CAMP: Vec3 = Vec3::new(25.0, -43.66, -196.0);
const FONT: &str = "fonts/DejaVuSans.ttf";

/// Окно прогулки. Размер — `WALK_SIZE=1280x720`.
pub fn run(assets: String, def: SceneDef, start: Option<String>, phone: phone::Options, port: Option<u16>, show: Option<crate::stage::Show>, light: Light) {
    let mut def = def;
    light.plain(&mut def);
    let safe = light != Light::Full;
    let size = std::env::var("WALK_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    // кадры без человека снимаем ровно в заданный размер
    let test = std::env::var("WALK_TOUR").is_ok();
    let mut resolution = bevy::window::WindowResolution::from(size.unwrap_or((1280u32, 720u32)));
    // лёгкий режим рисует точка в точку, а не вчетверо больше для Retina
    if test || safe {
        resolution = resolution.with_scale_factor_override(1.0);
    }
    let world = def.world.clone().unwrap_or_else(|| "dusk".into());
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin { file_path: assets, ..default() })
            .set(WindowPlugin { primary_window: Some(Window { title: "Большая карта".into(), resolution, ..default() }), ..default() }),
    )
    .insert_resource(ClearColor(srgb(def.background)))
    .insert_resource(GlobalAmbientLight { brightness: def.ambient, ..default() })
    .insert_resource(crate::look::shadow_map())
    .insert_resource(StateFont(FONT.into()))
    .insert_resource(View { third: std::env::var("WALK_FIRST").is_err(), ..default() })
    .insert_resource(Def(def))
    .add_plugins((
        HomePhysicsPlugin,
        PlayerPlugin,
        HomePlugin(CampSource { dir: "homes".into(), camp: "map".into() }),
        WalkPlugin,
        DuskWorldPlugin { root: format!("worlds/{world}") },
        DuskWalkPlugin { root: format!("worlds/{world}"), start },
        companion::CompanionPlugin,
        // стоянка у западного края карты: въездом к дороге
        camp_lot::CampLotPlugin { at: Transform::from_translation(CAMP).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)) },
    ))
    .add_plugins(crate::walk_phone::WalkPhonePlugin(phone))
    .add_plugins(crate::valley::ValleyMcp { port })
    .add_plugins(crate::stage::StagePlugin(std::sync::Mutex::new(show)))
    .add_systems(Startup, light_and_camera);
    if !safe {
        app.add_plugins((
            // дальняя деревня: просёлок уходит с кольца на запад
            village::VillagePlugin { file: format!("worlds/{world}/dusk.village.ron") },
            // сказочный лес с улочкой: луг к востоку от кольца, весь из кода
            fairy::FairyPlugin,
        ));
    }
    if !test || safe {
        app.add_plugins(crate::guard::GuardPlugin { light });
    }
    if !test {
        app.add_plugins(hud::HudPlugin { font: FONT.into() });
    }
    // на слабом компьютере физика не копит долг: лучше замедлиться, чем встать
    app.insert_resource(Time::<Virtual>::from_max_delta(std::time::Duration::from_millis(100)));
    app.run();
}

#[derive(Resource)]
pub struct Def(pub SceneDef);

fn light_and_camera(mut commands: Commands, def: Res<Def>) {
    for l in &def.0.lights {
        if let Lamp::Directional { illuminance, from, to, shadows, color, .. } = l {
            commands.spawn((
                crate::look::sun(*illuminance, color.rgb(), *shadows),
                Transform::from_translation(v3(*from)).looking_at(v3(*to), Vec3::Y),
            ));
        }
    }
    commands.spawn((Name::new("глаза"), Eyes, Transform::default()));
    let camera = commands.spawn((Name::new("камера"), WalkCamera, Camera3d::default(), IsDefaultUiCamera, Projection::from(PerspectiveProjection { near: 0.05, ..default() }), Transform::default())).id();
    crate::look::apply_to_camera(&mut commands, camera, &def.0.look, def.0.background);
}
