//! Физика без окна: вещи падают, герой поднимается по ступеням, стена
//! держит, дверь открывается и закрывается.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use home_walk::physics::{ground, house_body, house_part, loose, spawn_door, Door};
use home_walk::player::{MovesConfig, FLOAT};
use home_walk::*;
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        bevy::world_serialization::WorldSerializationPlugin,
        HomePhysicsPlugin,
        PlayerPlugin,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 64.0)));
    app.finish();
    app.world_mut().spawn((ground(Collider::half_space(Vec3::Y)), Transform::default()));
    app
}

fn run(app: &mut App, secs: f32) {
    for _ in 0..(secs * 64.0) as usize {
        app.update();
    }
}

fn player(app: &mut App, feet: Vec3) -> Entity {
    app.world_mut()
        .run_system_cached_with(
            |In(p): In<Vec3>, mut c: Commands, mut a: ResMut<Assets<MovesConfig>>| spawn_player(&mut c, &mut a, p),
            feet,
        )
        .unwrap()
}

fn pos(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Transform>(e).unwrap().translation
}

#[test]
fn loose_things_fall_and_rest() {
    let mut app = app();
    let b = app.world_mut().spawn((loose(Collider::cuboid(0.2, 0.2, 0.2), 0.5), Transform::from_xyz(0.0, 2.0, 0.0))).id();
    run(&mut app, 3.0);
    assert!((pos(&app, b).y - 0.1).abs() < 0.02, "{}", pos(&app, b));
}

#[test]
fn player_climbs_steps_and_is_stopped_by_wall() {
    let mut app = app();
    let h = app.world_mut().spawn((house_body(false), Transform::default())).id();
    // четыре ступени по 0,3 м, площадка и стена
    for i in 0..4 {
        let y = 0.3 * (i + 1) as f32;
        let far = if i == 3 { 6.0 } else { 0.3 };
        app.world_mut().spawn((
            house_part(Vec3::new(1.0, y, far)),
            Transform::from_xyz(0.0, y / 2.0, -(1.0 + 0.3 * i as f32 + far / 2.0)),
            ChildOf(h),
        ));
    }
    app.world_mut().spawn((house_part(Vec3::new(4.0, 3.0, 0.1)), Transform::from_xyz(0.0, 1.5, -5.0), ChildOf(h)));
    let p = player(&mut app, Vec3::ZERO);
    run(&mut app, 0.5);
    app.world_mut().resource_mut::<PlayerInput>().walk = Vec2::Y;
    run(&mut app, 5.0);
    let q = pos(&app, p);
    assert!((q.y - FLOAT - 1.2).abs() < 0.12, "не поднялся: {q}");
    assert!(q.z < -4.5 && q.z > -4.75, "стена не держит: {q}");
}

#[test]
fn player_pushes_loose_box() {
    let mut app = app();
    let b = app.world_mut().spawn((loose(Collider::cuboid(0.5, 0.6, 0.5), 4.0), Transform::from_xyz(0.0, 0.3, -1.5))).id();
    player(&mut app, Vec3::ZERO);
    app.world_mut().resource_mut::<PlayerInput>().walk = Vec2::Y;
    run(&mut app, 2.5);
    assert!(pos(&app, b).z < -2.0, "{}", pos(&app, b));
}

#[test]
fn door_opens_and_closes() {
    let mut app = app();
    let tf = Transform::from_xyz(3.0, 0.0, 1.0).with_rotation(Quat::from_rotation_y(0.7));
    let h = app.world_mut().spawn((house_body(false), tf)).id();
    let d = app
        .world_mut()
        .run_system_cached_with(
            |In((h, tf)): In<(Entity, Transform)>, mut c: Commands| {
                spawn_door(&mut c, h, tf, Vec3::new(1.0, 1.2, 1.4), Vec3::new(-0.4, 1.0, 0.0), Vec3::new(0.78, 1.95, 0.06), 1.9)
            },
            (h, tf),
        )
        .unwrap();
    let angle = |app: &App| {
        let r = tf.rotation.inverse() * app.world().get::<Transform>(d).unwrap().rotation;
        r.to_euler(EulerRot::YXZ).0
    };
    run(&mut app, 1.0);
    assert!(angle(&app).abs() < 0.05, "закрытая дверь: {}", angle(&app));
    app.world_mut().get_mut::<Door>(d).unwrap().open = true;
    run(&mut app, 4.0);
    assert!((angle(&app) - 1.9).abs() < 0.1, "открытая дверь: {}", angle(&app));
    app.world_mut().get_mut::<Door>(d).unwrap().open = false;
    run(&mut app, 4.0);
    assert!(angle(&app).abs() < 0.1, "закрылась: {}", angle(&app));
}
