//! Настоящие дома из assets/homes: герой сам заходит в дверь и доходит до
//! каждого места. Без окна и видеокарты.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use home_walk::home::{v, Home, Spawned};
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
    .add_plugins(HomePlugin(CampSource { dir: "homes".into(), camp: "camp".into() }))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 64.0)));
    app.finish();
    for _ in 0..2000 {
        app.update();
        if app.world().contains_resource::<Spawned>() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.world().contains_resource::<Spawned>(), "лагерь не загрузился");
    app
}

fn run(app: &mut App, secs: f32) {
    for _ in 0..(secs * 64.0) as usize {
        app.update();
    }
}

struct Walker {
    hero: Entity,
    home: GlobalTransform,
}

impl Walker {
    fn feet(&self, app: &App) -> Vec3 {
        app.world().get::<Transform>(self.hero).unwrap().translation - Vec3::Y * FLOAT
    }
    /// Идти к точке в координатах дома.
    fn go(&self, app: &mut App, what: &str, p: Vec3) {
        let goal = self.home.transform_point(p);
        for _ in 0..(9 * 64) {
            let d = (goal - self.feet(app)).with_y(0.0);
            if d.length() < 0.16 {
                break;
            }
            let mut i = app.world_mut().resource_mut::<PlayerInput>();
            i.yaw = (-d.x).atan2(-d.z);
            i.walk = Vec2::Y * (d.length() * 2.0).clamp(0.35, 1.0);
            app.update();
        }
        app.world_mut().resource_mut::<PlayerInput>().walk = Vec2::ZERO;
        run(app, 0.3);
        let at = self.home.affine().inverse().transform_point3(self.feet(app));
        assert!((at - p).with_y(0.0).length() < 0.3 && (at.y - p.y).abs() < 0.2, "{what}: шёл к {p}, стоит в {at}");
        println!("{what}: дошёл, {at:.2}");
    }
}

fn enter(app: &mut App, name: &str, outside: Vec3) -> (Walker, data::HomeDef) {
    let mut q = app.world_mut().query::<(&Home, &GlobalTransform)>();
    run(app, 0.1);
    let (def, home) = q.iter(app.world()).find(|(h, _)| h.0.name == name).map(|(h, g)| (h.0.clone(), *g)).unwrap();
    let mut doors = app.world_mut().query::<&mut Door>();
    for mut d in doors.iter_mut(app.world_mut()) {
        d.open = true;
    }
    run(app, 4.0);
    let at = home.transform_point(outside);
    let hero = app
        .world_mut()
        .run_system_cached_with(
            |In(p): In<Vec3>, mut c: Commands, mut a: ResMut<Assets<MovesConfig>>| spawn_player(&mut c, &mut a, p),
            at,
        )
        .unwrap();
    run(app, 0.5);
    (Walker { hero, home }, def)
}

#[test]
fn walk_through_wooden_house() {
    let mut app = app();
    let (w, def) = enter(&mut app, "claude", Vec3::new(1.1, 0.0, 3.6));
    let f = 1.2;
    w.go(&mut app, "порог", Vec3::new(1.1, f, 1.2));
    w.go(&mut app, "у двери", Vec3::new(1.1, f, 0.1));
    w.go(&mut app, "середина", Vec3::new(-0.6, f, 0.1));
    for key in ["armchair", "desk", "wheel", "loft", "bed"] {
        w.go(&mut app, key, v(def.seats.iter().find(|s| s.key == key).unwrap().exit));
    }
    w.go(&mut app, "обратно к двери", Vec3::new(1.1, f, 0.1));
    w.go(&mut app, "порог", Vec3::new(1.1, f, 1.2));
    w.go(&mut app, "на улицу", Vec3::new(1.1, 0.0, 3.6));
}

#[test]
fn walk_through_bus() {
    let mut app = app();
    let (w, def) = enter(&mut app, "bus", Vec3::new(1.88, 0.0, 2.2));
    let f = 0.97;
    w.go(&mut app, "вошёл", Vec3::new(1.88, f, 0.1));
    for key in ["wheel", "desk", "sofa"] {
        w.go(&mut app, key, v(def.seats.iter().find(|s| s.key == key).unwrap().exit));
    }
    w.go(&mut app, "проход", Vec3::new(-1.75, f, -0.3));
    w.go(&mut app, "кровать", v(def.seats.iter().find(|s| s.key == "bed").unwrap().exit));
    w.go(&mut app, "проход", Vec3::new(-1.75, f, -0.3));
    w.go(&mut app, "душ", Vec3::new(-1.70, f, 0.42));
}
