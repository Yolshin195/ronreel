//! Герой обходит деревню: таверна, домик, паровая повозка — внутрь, ко всем
//! местам и обратно. И проверка файлов: у всего, что стоит, есть модель,
//! вид издали и записи. Без окна и видеокарты.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use camp_lot::vehicle::Vehicle;
use home_walk::data::parse;
use home_walk::home::{v, Home};
use home_walk::physics::{ground, Door};
use home_walk::player::{MovesConfig, FLOAT};
use home_walk::*;
use std::time::Duration;
use village::{VillageDef, VillagePlugin, VillageSpawned};

const FILE: &str = include_str!("../../../assets/worlds/dusk/dusk.village.ron");
const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

fn app(input: bool) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin { file_path: ASSETS.into(), ..default() }, bevy::mesh::MeshPlugin, bevy::world_serialization::WorldSerializationPlugin));
    if input {
        app.add_plugins(bevy::input::InputPlugin);
    }
    app.add_plugins((bevy::image::ImagePlugin::default(), bevy::gltf::GltfPlugin::default()))
        .register_asset_loader(bevy::image::ImageLoader::new(bevy::image::CompressedImageFormats::NONE))
        .init_asset::<StandardMaterial>()
        .add_plugins((HomePhysicsPlugin, PlayerPlugin, VillagePlugin { file: "worlds/dusk/dusk.village.ron".into() }))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 64.0)));
    if input {
        app.add_plugins(WalkPlugin);
        app.world_mut().spawn((walk::Eyes, Transform::default()));
    }
    // земля под деревней ровная; в игре её стелет сама карта
    app.world_mut().spawn((ground(avian3d::prelude::Collider::cuboid(300.0, 1.0, 300.0)), Transform::from_xyz(-1010.0, 3.56, 640.0)));
    app.finish();
    for _ in 0..6000 {
        app.update();
        let l = app.world().resource::<home::Loading>();
        if app.world().contains_resource::<VillageSpawned>() && l.ready >= l.total {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    app.world_mut().resource_mut::<home::Loading>().spawned = true; // в игре это делает карта
    assert!(app.world().contains_resource::<VillageSpawned>(), "деревня не загрузилась");
    app
}

fn run(app: &mut App, secs: f32) {
    for _ in 0..(secs * 64.0) as usize {
        app.update();
    }
}

fn find(app: &mut App, name: &str) -> (Entity, data::HomeDef, GlobalTransform) {
    let mut q = app.world_mut().query::<(Entity, &Home, &GlobalTransform)>();
    q.iter(app.world()).find(|(_, h, _)| h.0.name == name).map(|(e, h, g)| (e, h.0.clone(), *g)).unwrap()
}

/// Пройти по точкам в координатах дома, начиная с первой.
fn stroll(name: &str, way: &[(&str, Vec3)]) {
    let mut app = app(false);
    run(&mut app, 0.1);
    let (_, _, home) = find(&mut app, name);
    let mut q = app.world_mut().query::<&Door>();
    assert!(q.iter(app.world()).any(|d| d.open), "двери деревни должны быть открыты с начала");
    let start = home.transform_point(way[0].1);
    let hero = app
        .world_mut()
        .run_system_cached_with(|In(p): In<Vec3>, mut c: Commands, mut a: ResMut<Assets<MovesConfig>>| spawn_player(&mut c, &mut a, p), start)
        .unwrap();
    // двери повозки открывает герой, у домов они уже открыты
    let mut q = app.world_mut().query::<&mut Door>();
    q.iter_mut(app.world_mut()).for_each(|mut d| d.open = true);
    run(&mut app, 4.0);
    let at = |app: &App| home.affine().inverse().transform_point3(app.world().get::<Transform>(hero).unwrap().translation - Vec3::Y * FLOAT);
    for (what, p) in way {
        for _ in 0..(9 * 64) {
            let d = (*p - at(&app)).with_y(0.0);
            if d.length() < 0.14 {
                break;
            }
            let w = home.rotation() * d;
            let mut i = app.world_mut().resource_mut::<PlayerInput>();
            i.yaw = (-w.x).atan2(-w.z);
            i.walk = Vec2::Y * (d.length() * 2.0).clamp(0.35, 1.0);
            app.update();
        }
        app.world_mut().resource_mut::<PlayerInput>().walk = Vec2::ZERO;
        run(&mut app, 0.3);
        let now = at(&app);
        assert!((now - *p).with_y(0.0).length() < 0.3 && (now.y - p.y).abs() < 0.2, "{name}, {what}: шёл к {p}, стоит в {now}");
    }
}

fn seat(name: &str, key: &str) -> Vec3 {
    let d: data::HomeDef = parse(name, &std::fs::read_to_string(format!("{ASSETS}/homes/{name}.ron")).unwrap()).unwrap();
    v(d.seats.iter().find(|s| s.key == key).unwrap().exit)
}

#[test]
fn tavern() {
    let (n, f, x) = ("village_tavern", 0.55, -1.6);
    let (out, door, hall) = (Vec3::new(x, 0.0, 6.4), Vec3::new(x, f, 3.7), Vec3::new(x, f, 1.6));
    stroll(n, &[("у крыльца", out), ("порог", door), ("зал", hall), ("стол 3", seat(n, "table3")), ("зал", Vec3::new(x, f, 0.3)), ("стол 1", seat(n, "table1")), ("зал", Vec3::new(1.4, f, -0.4)), ("стол 2", seat(n, "table2")), ("назад", Vec3::new(0.0, f, 0.1)), ("зал", hall), ("порог", door), ("вышел", out)]);
}

#[test]
fn cottage() {
    let (n, f, x) = ("village_cottage", 0.42, 0.01);
    let (out, door, room) = (Vec3::new(x, 0.0, 5.0), Vec3::new(x, f, 2.8), Vec3::new(x, f, 1.4));
    stroll(n, &[("у крыльца", out), ("порог", door), ("комната", room), ("кресло", seat(n, "armchair")), ("комната", Vec3::new(0.0, f, 0.2)), ("лавка", seat(n, "bench")), ("кровать", seat(n, "bed")), ("назад", Vec3::new(0.0, f, 0.1)), ("комната", room), ("порог", door), ("вышел", out)]);
}

#[test]
fn steam_wagon() {
    let (n, f, x) = ("steam", 1.1, 0.01);
    let aisle = |key: &str| seat(n, key).with_z(0.02);
    let (out, door, room) = (Vec3::new(x, 0.0, -2.8), Vec3::new(x, f, -1.08), Vec3::new(x, f, -0.1));
    stroll(n, &[("у лесенки", out), ("порог", door), ("внутри", room), ("проход", aisle("sofa")), ("кровать", seat(n, "sofa")), ("проход", aisle("desk")), ("стол", seat(n, "desk")), ("назад", aisle("sofa")), ("внутри", room), ("порог", door), ("вышел", out)]);
}

/// Клавишей E садятся за руль повозки прямо с земли; и она — единственная машина деревни.
#[test]
fn wagon_wheel_by_key() {
    let mut app = app(true);
    let (_, def, home) = find(&mut app, "steam");
    let wheel = def.seats.iter().find(|s| s.key == "wheel").unwrap().clone();
    let feet = home.transform_point(v(wheel.exit));
    let camp: data::CampDef = parse("lot", include_str!("../../../assets/homes/lot.ron")).unwrap();
    app.insert_resource(home::Spawned(data::CampDef { spawn: (feet.x, feet.y, feet.z), ..camp }));
    app.update();
    let d = home.transform_point(v(wheel.eye)) - (feet + Vec3::Y * 1.57);
    {
        let mut i = app.world_mut().resource_mut::<PlayerInput>();
        (i.yaw, i.pitch) = ((-d.x).atan2(-d.z), (d.y / d.with_y(0.0).length()).atan());
    }
    run(&mut app, 1.0);
    assert_eq!(app.world().resource::<walk::Focus>().label, "Сесть за руль");
    for sits in [true, false] {
        app.world_mut().write_message(bevy::input::keyboard::KeyboardInput {
            key_code: KeyCode::KeyE,
            logical_key: bevy::input::keyboard::Key::Character("".into()),
            state: bevy::input::ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyE);
        run(&mut app, 2.0);
        assert_eq!(app.world().resource::<walk::Seated>().0.is_some(), sits);
    }
    let mut q = app.world_mut().query::<&Vehicle>();
    assert_eq!(q.iter(app.world()).count(), 1);
    assert!(q.iter(app.world()).all(|c| c.parts.len() == c.def.removable.len()), "не все съёмные узлы нашлись");
}

/// У каждой вещи есть запись и обе модели, а в файле моделей нет ничего лишнего.
#[test]
fn every_thing_has_its_model() {
    let def: VillageDef = parse("village", FILE).unwrap();
    let glb = std::fs::read(format!("{ASSETS}/{}", def.model)).unwrap();
    let json = String::from_utf8_lossy(&glb[20..20 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize]).into_owned();
    for (name, _, _, size) in &def.place {
        assert!(def.kinds.contains_key(name), "нет записи «{name}»");
        assert!((0.3..3.0).contains(size), "{name}: размер {size}");
    }
    for name in def.kinds.keys() {
        assert!(def.place.iter().any(|p| p.0 == *name), "«{name}» нигде не стоит");
        for n in [name.clone(), format!("{name}_lo")] {
            assert!(json.contains(&format!("\"{n}\"")), "нет модели «{n}»");
        }
    }
    let glade = Vec2::ZERO;
    assert!(def.homes.iter().all(|h| Vec2::new(h.at.0, h.at.2).distance(glade) > 800.0), "деревня должна быть далеко от поляны");
}
