//! Машина без окна: стоит, едет, тормозит, поворачивает, держится на склоне.

use avian3d::prelude::*;
use bevy::prelude::*;
use home_drive::*;
use std::time::Duration;

fn app() -> App {
    let mut a = App::new();
    a.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default(), HomeDrivePlugin))
        .insert_resource(Gravity(Vec3::NEG_Y * 9.81))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 64.0)));
    a.finish();
    a.cleanup();
    a
}

fn spec() -> VehicleSpec {
    VehicleSpec::parse(include_str!("../vehicles/box.ron")).unwrap()
}

/// Плоская земля, наклонённая на `slope` градусов вдоль X.
fn ground(a: &mut App, slope: f32) {
    let r = Quat::from_rotation_z(slope.to_radians());
    a.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(4000.0, 1.0, 4000.0),
        CollisionLayers::from_bits(WORLD, u32::MAX),
        Transform::from_translation(r * Vec3::NEG_Y * 0.5).with_rotation(r),
    ));
}

fn car(a: &mut App, slope: f32) -> Entity {
    let r = Quat::from_rotation_z(slope.to_radians());
    let s = spec();
    let e = spawn_vehicle(&mut a.world_mut().commands(), s, Transform::from_translation(r * Vec3::Y * 0.1).with_rotation(r), VehicleLayers::default());
    a.world_mut().flush();
    a.world_mut().entity_mut(e).insert(Driver(Entity::PLACEHOLDER));
    e
}

fn go(a: &mut App, e: Entity, input: DriveInput, secs: f32) {
    *a.world_mut().get_mut::<DriveInput>(e).unwrap() = input;
    for _ in 0..(secs * 64.0) as usize {
        a.update();
    }
}

fn tf(a: &App, e: Entity) -> Transform {
    *a.world().get::<Transform>(e).unwrap()
}
fn v(a: &App, e: Entity) -> &Vehicle {
    a.world().get::<Vehicle>(e).unwrap()
}
fn upright(a: &App, e: Entity) -> f32 {
    (tf(a, e).rotation * Vec3::Y).y
}

#[test]
fn stands_on_its_wheels_at_the_right_height() {
    let mut a = app();
    ground(&mut a, 0.0);
    let e = car(&mut a, 0.0);
    go(&mut a, e, default(), 3.0);
    assert_eq!(v(&a, e).grounded(), 4);
    let t = tf(&a, e);
    println!("покой: {:?}", t.translation);
    assert!(t.translation.y.abs() < 0.04, "{:?}", t.translation);
    assert!(upright(&a, e) > 0.999);
}

#[test]
fn speeds_up_calmly_and_brakes_to_a_stop() {
    let mut a = app();
    ground(&mut a, 0.0);
    let e = car(&mut a, 0.0);
    go(&mut a, e, default(), 1.0);
    go(&mut a, e, DriveInput { gas: 1.0, ..default() }, 5.0);
    let s5 = v(&a, e).speed;
    go(&mut a, e, DriveInput { gas: 1.0, ..default() }, 20.0);
    let top = v(&a, e).speed;
    let x0 = tf(&a, e).translation.x;
    go(&mut a, e, DriveInput { brake: 1.0, ..default() }, 5.0);
    let stop = tf(&a, e).translation.x - x0;
    println!("5 с: {:.1} км/ч, потолок {:.1} км/ч, тормозной путь {stop:.1} м", s5 * 3.6, top * 3.6);
    assert!(s5 > 5.0 && s5 < 11.0);
    assert!(top > 12.0 && top <= 17.1);
    assert!(v(&a, e).speed.abs() < 0.05);
    assert!(stop > 10.0 && stop < 45.0);
}

#[test]
fn full_lock_at_speed_does_not_tip_over() {
    let mut a = app();
    ground(&mut a, 0.0);
    let e = car(&mut a, 0.0);
    go(&mut a, e, DriveInput { gas: 1.0, ..default() }, 14.0);
    let mut least = 1.0f32;
    for k in 0..12 {
        // руль до упора то в одну, то в другую сторону
        go(&mut a, e, DriveInput { gas: 0.8, steer: if k % 6 < 3 { 1.0 } else { -1.0 }, ..default() }, 1.0);
        least = least.min(upright(&a, e));
    }
    println!("крен в самом резком месте: {:.1}°", least.acos().to_degrees());
    assert!(least > 0.98, "{least}");
}

#[test]
fn turns_right_when_steering_right() {
    let mut a = app();
    ground(&mut a, 0.0);
    let e = car(&mut a, 0.0);
    go(&mut a, e, DriveInput { gas: 0.5, steer: 1.0, ..default() }, 5.0);
    let f = tf(&a, e).rotation * Vec3::X;
    assert!(tf(&a, e).translation.z > 1.0, "{:?} {f:?}", tf(&a, e).translation);
}

#[test]
fn holds_on_a_slope_and_climbs_it() {
    let mut a = app();
    ground(&mut a, 7.0); // 12 %, круче, чем дорога на карте
    let e = car(&mut a, 7.0);
    go(&mut a, e, DriveInput { handbrake: true, ..default() }, 2.0);
    let p = tf(&a, e).translation;
    go(&mut a, e, DriveInput { handbrake: true, ..default() }, 6.0);
    let slid = tf(&a, e).translation.distance(p);
    go(&mut a, e, DriveInput { gas: 1.0, ..default() }, 8.0);
    println!("сползла за 6 с: {:.3} м, в гору через 8 с: {:.1} км/ч", slid, v(&a, e).speed * 3.6);
    assert!(slid < 0.05);
    assert!(v(&a, e).speed > 4.0);
}

#[test]
fn pushes_barrels_and_stays_on_the_road() {
    let mut a = app();
    ground(&mut a, 0.0);
    let e = car(&mut a, 0.0);
    let barrel = a
        .world_mut()
        .spawn((RigidBody::Dynamic, Collider::cylinder(0.3, 0.9), Mass(25.0), CollisionLayers::from_bits(LOOSE, WORLD | HOUSE | LOOSE), Transform::from_xyz(25.0, 0.45, 0.2)))
        .id();
    go(&mut a, e, DriveInput { gas: 1.0, ..default() }, 7.0);
    let b = a.world().get::<Transform>(barrel).unwrap().translation;
    println!("бочка улетела на {:.1} м", b.distance(Vec3::new(25.0, 0.45, 0.2)));
    assert!(b.distance(Vec3::new(25.0, 0.45, 0.2)) > 1.0);
    assert!(upright(&a, e) > 0.98 && v(&a, e).speed > 4.0);
}

#[test]
fn without_a_driver_it_stays_parked() {
    let mut a = app();
    ground(&mut a, 5.0);
    let e = car(&mut a, 5.0);
    a.world_mut().entity_mut(e).remove::<Driver>();
    go(&mut a, e, DriveInput { gas: 1.0, ..default() }, 5.0);
    assert!(v(&a, e).speed.abs() < 0.05);
}
