//! Герой сам обходит стоянку: заходит в каждый дом, доходит до всех мест и
//! выходит. Стоянка поставлена как на большой карте: сдвинута и повёрнута.
//! Без окна и видеокарты.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use camp_lot::vehicle::Vehicle;
use camp_lot::{CampLotPlugin, LotSpawned};
use home_walk::home::{v, Home, Reach, Spot};
use home_walk::physics::Door;
use home_walk::player::{MovesConfig, FLOAT};
use home_walk::*;
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin { file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(), ..default() },
        bevy::mesh::MeshPlugin,
        bevy::world_serialization::WorldSerializationPlugin,
        HomePhysicsPlugin,
        PlayerPlugin,
    ))
    .init_asset::<StandardMaterial>()
    .add_plugins(CampLotPlugin { at: Transform::from_xyz(25.0, -43.77, -196.0).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)) })
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 64.0)));
    app.finish();
    for _ in 0..3000 {
        app.update();
        if app.world().contains_resource::<LotSpawned>() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.world().contains_resource::<LotSpawned>(), "стоянка не загрузилась");
    app
}

fn run(app: &mut App, secs: f32) {
    for _ in 0..(secs * 64.0) as usize {
        app.update();
    }
}

struct Walker {
    hero: Entity,
    body: Entity,
    home: GlobalTransform,
    def: data::HomeDef,
}

impl Walker {
    fn at(&self, app: &App) -> Vec3 {
        let feet = app.world().get::<Transform>(self.hero).unwrap().translation - Vec3::Y * FLOAT;
        self.home.affine().inverse().transform_point3(feet)
    }
    /// Идти к точке в координатах дома. Вернёт, дошёл ли.
    fn go(&self, app: &mut App, p: Vec3) -> bool {
        for _ in 0..(9 * 64) {
            let d = (p - self.at(app)).with_y(0.0);
            if d.length() < 0.14 {
                break;
            }
            let w = self.home.rotation() * d;
            let mut i = app.world_mut().resource_mut::<PlayerInput>();
            i.yaw = (-w.x).atan2(-w.z);
            i.walk = Vec2::Y * (d.length() * 2.0).clamp(0.35, 1.0);
            app.update();
        }
        app.world_mut().resource_mut::<PlayerInput>().walk = Vec2::ZERO;
        run(app, 0.3);
        let at = self.at(app);
        (at - p).with_y(0.0).length() < 0.3 && (at.y - p.y).abs() < 0.2
    }
    fn must(&self, app: &mut App, what: &str, p: Vec3) {
        assert!(self.go(app, p), "{} {what}: шёл к {p}, стоит в {}", self.def.name, self.at(app));
        println!("{} {what}: дошёл, {:.2}", self.def.name, self.at(app));
    }
    fn seat(&self, key: &str) -> Vec3 {
        v(self.def.seats.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("нет места {key}")).exit)
    }
}

fn enter(app: &mut App, name: &str, outside: Vec3) -> Walker {
    run(app, 0.1);
    let mut q = app.world_mut().query::<(Entity, &Home, &GlobalTransform)>();
    let (body, def, home) = q.iter(app.world()).find(|(_, h, _)| h.0.name == name).map(|(e, h, g)| (e, h.0.clone(), *g)).unwrap();
    let at = home.transform_point(outside);
    let hero = app
        .world_mut()
        .run_system_cached_with(|In(p): In<Vec3>, mut c: Commands, mut a: ResMut<Assets<MovesConfig>>| spawn_player(&mut c, &mut a, p), at)
        .unwrap();
    run(app, 0.5);
    Walker { hero, body, home, def }
}

fn doors(app: &mut App, open: bool) {
    let mut q = app.world_mut().query::<&mut Door>();
    for mut d in q.iter_mut(app.world_mut()) {
        d.open = open;
    }
    run(app, 4.0);
}

/// Снаружи через дверь к местам и обратно. `gate`: на улице, порог, внутри;
/// `aisle` — проход, `back` — путь по проходу назад к двери.
fn tour(name: &str, gate: [Vec3; 3], inside: &[&str], aisle: Vec3, back: &[Vec3]) {
    let mut app = app();
    let w = enter(&mut app, name, gate[0]);
    assert!(!w.go(&mut app, gate[2]), "{name}: прошёл сквозь закрытую дверь");
    w.must(&mut app, "отошёл", gate[0]);
    doors(&mut app, true);
    for (p, what) in gate.iter().zip(["у ступеней", "порог", "внутри"]) {
        w.must(&mut app, what, *p);
    }
    for key in inside {
        w.must(&mut app, "проход", aisle.with_x(w.seat(key).x));
        w.must(&mut app, key, w.seat(key));
    }
    for p in back {
        w.must(&mut app, "назад по проходу", *p);
    }
    for (p, what) in gate.iter().rev().zip(["внутри", "порог", "вышел"]) {
        w.must(&mut app, what, *p);
    }
}

#[test]
fn cricket() {
    let (f, x) = (1.2, 0.38);
    tour("cricket", [Vec3::new(x, 0.0, 2.9), Vec3::new(x, f, 1.17), Vec3::new(x, f, 0.1)], &["sofa", "bed"], Vec3::new(0.0, f, 0.0), &[Vec3::new(x, f, 0.0)]);
}

#[test]
fn bruin() {
    let f = 1.45;
    tour("bruin", [Vec3::new(-6.7, 0.0, 0.0), Vec3::new(-4.64, f, 0.0), Vec3::new(-4.0, f, -0.02)], &["desk", "sofa", "bed"], Vec3::new(0.0, f, -0.05), &[Vec3::new(-4.0, f, -0.05)]);
}

#[test]
fn whale() {
    let (f, x) = (1.45, -3.74);
    tour("whale", [Vec3::new(x, 0.0, 3.2), Vec3::new(x, f, 1.25), Vec3::new(x, f, 0.1)], &["sofa", "desk", "bed"], Vec3::new(0.0, f, 0.0), &[Vec3::new(x, f, 0.0)]);
}

#[test]
fn steam() {
    let (f, x) = (1.1, 0.01);
    tour("steam", [Vec3::new(x, 0.0, -2.8), Vec3::new(x, f, -1.08), Vec3::new(x, f, -0.1)], &["sofa", "desk", "bed"], Vec3::new(0.0, f, 0.02), &[Vec3::new(x, f, 0.0)]);
}

#[test]
fn bus() {
    let f = 0.97;
    tour("bus", [Vec3::new(1.88, 0.0, 2.2), Vec3::new(1.88, f, 0.5), Vec3::new(1.88, f, 0.1)], &["wheel", "sofa", "bed"], Vec3::new(0.0, f, -0.22), &[Vec3::new(-0.3, f, -0.22), Vec3::new(0.45, f, 0.22)]);
}

/// За руль грузовика садятся снаружи, и только через открытую дверь кабины.
#[test]
fn cab_seat_needs_open_door() {
    let mut app = app();
    let w = enter(&mut app, "bruin", Vec3::new(1.8, 0.0, -3.0));
    w.must(&mut app, "к кабине", w.seat("wheel"));
    let ready = |app: &mut App| {
        let mut q = app.world_mut().query::<(&Spot, &ChildOf, Has<Reach>)>();
        q.iter(app.world()).filter(|(s, p, _)| p.parent() == w.body && matches!(s, Spot::Seat(s) if s.key == "wheel" || s.key == "mate")).all(|(_, _, r)| r)
    };
    assert!(!ready(&mut app));
    doors(&mut app, true);
    assert!(ready(&mut app));
    doors(&mut app, false);
    assert!(!ready(&mut app));
}

/// Числа для езды сходятся с моделью: все колёса и съёмные узлы на месте.
#[test]
fn vehicle_files_match_models() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/homes");
    let mut app = app();
    let mut q = app.world_mut().query::<(&Home, &Vehicle)>();
    assert_eq!(q.iter(app.world()).count(), 5);
    for (h, c) in q.iter(app.world()) {
        let glb = std::fs::read(format!("{dir}/shells/{}.glb", h.0.shell)).unwrap();
        let json = String::from_utf8_lossy(&glb[20..20 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize]).into_owned();
        for n in c.def.removable.iter().chain(c.def.wheels.iter().map(|w| &w.node)).chain(c.def.cab.iter().map(|d| &d.door.node)) {
            assert!(json.contains(&format!("\"{n}\"")), "{}: нет узла {n}", h.0.name);
        }
        assert!(std::path::Path::new(&format!("{dir}/shells/{}.glb", c.def.lod)).exists());
        for w in &c.def.wheels {
            assert!((w.at.1 - w.radius).abs() < 0.03, "{} {}: колесо не касается земли", h.0.name, w.node);
        }
    }
}

/// Весь путь клавишей E: открыть дверь кабины, сесть за руль, встать; U снимает
/// и возвращает съёмное только у той машины, где стоит герой.
#[test]
fn keys_open_cab_sit_and_strip() {
    for name in ["cricket", "bruin", "whale", "steam"] {
        let mut app = App::new();
        let mut camp: data::CampDef = data::parse("lot", include_str!("../../../assets/homes/lot.ron")).unwrap();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            bevy::input::InputPlugin,
            AssetPlugin { file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(), ..default() },
            bevy::mesh::MeshPlugin,
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .init_asset::<StandardMaterial>()
        .init_asset::<Image>()
        .add_plugins((HomePhysicsPlugin, PlayerPlugin, CampLotPlugin { at: Transform::default() }, WalkPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 64.0)));
        app.world_mut().spawn((walk::Eyes, Transform::default()));
        app.finish();
        for _ in 0..3000 {
            app.update();
            if app.world().resource::<home::Loading>().ready >= app.world().resource::<home::Loading>().total {
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        let mut q = app.world_mut().query::<(Entity, &Home, &GlobalTransform)>();
        let (body, def, home) = q.iter(app.world()).find(|(_, h, _)| h.0.name == name).map(|(e, h, g)| (e, h.0.clone(), *g)).unwrap();
        let wheel = def.seats.iter().find(|s| s.key == "wheel").unwrap().clone();
        let feet = home.transform_point(v(wheel.exit));
        camp.spawn = (feet.x, feet.y, feet.z);
        app.insert_resource(home::Spawned(camp));
        app.update();
        // смотреть на место водителя
        let d = home.transform_point(v(wheel.eye)) - (feet + Vec3::Y * 1.57);
        let look = |app: &mut App| {
            let mut i = app.world_mut().resource_mut::<PlayerInput>();
            (i.yaw, i.pitch) = ((-d.x).atan2(-d.z), (d.y / d.with_y(0.0).length()).atan());
        };
        look(&mut app);
        run(&mut app, 1.0);
        let label = |app: &App| app.world().resource::<walk::Focus>().label.clone();
        let press = |app: &mut App, k: KeyCode| {
            app.world_mut().write_message(bevy::input::keyboard::KeyboardInput {
                key_code: k,
                logical_key: bevy::input::keyboard::Key::Character("".into()),
                state: bevy::input::ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(k);
            run(app, 2.0);
        };
        // у повозки площадка водителя открытая, дверей кабины нет
        if name != "steam" {
            assert_eq!(label(&app), "Открыть дверь", "{name}");
            press(&mut app, KeyCode::KeyE);
        }
        assert_eq!(label(&app), "Сесть за руль", "{name}");
        press(&mut app, KeyCode::KeyE);
        assert!(app.world().resource::<walk::Seated>().0.is_some(), "{name}: не сел");
        press(&mut app, KeyCode::KeyE);
        assert!(app.world().resource::<walk::Seated>().0.is_none(), "{name}: не встал");
        press(&mut app, KeyCode::KeyU);
        let mut q = app.world_mut().query::<(Entity, &Vehicle)>();
        let (mut mine, mut other) = (vec![], 0);
        for (e, c) in q.iter(app.world()) {
            assert_eq!(c.parts.len(), c.def.removable.len(), "{}: не все съёмные узлы нашлись", c.def.title);
            assert_eq!(c.bare, e == body, "{}", c.def.title);
            if e == body { mine = c.parts.clone() } else { other += 1 }
        }
        assert_eq!(other, 4);
        assert!(mine.iter().all(|e| app.world().get::<Visibility>(*e) == Some(&Visibility::Hidden)));
    }
}
