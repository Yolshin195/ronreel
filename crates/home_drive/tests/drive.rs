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

/// Два дома друг за другом: дышло заднего в трёх метрах от крюка переднего.
fn caravan(a: &mut App, slope: f32, gap: f32, side: f32) -> (Entity, Entity) {
    let front = car(a, slope);
    let rear = car(a, slope);
    let s = spec();
    let (lo, hi) = s.ends();
    let (hook, bar) = (Vec3::new(lo - 1.25, hitch::BALL, 0.0), Vec3::new(hi + 1.25, hitch::BALL, 0.0));
    let r = Quat::from_rotation_z(slope.to_radians());
    let back = Transform::from_translation(r * Vec3::new(lo - hi - 2.5 - gap, 0.1, side)).with_rotation(r);
    let mut w = a.world_mut().entity_mut(rear);
    w.insert((back, Position(back.translation), Rotation(back.rotation))).remove::<Driver>();
    let ft = tf(a, front);
    hitch::couple(&mut a.world_mut().commands(), (front, &ft, hook), (rear, &back, bar));
    a.world_mut().flush();
    (front, rear)
}

/// Угол между домами, градусы, и насколько разошлись крюк и дышло, м.
fn bend(a: &App, front: Entity, rear: Entity) -> (f32, f32) {
    let t = a.world().get::<Towed>(rear).expect("отцепился");
    let (f, r) = (tf(a, front), tf(a, rear));
    let angle = (f.rotation * Vec3::X).angle_between(r.rotation * Vec3::X).to_degrees();
    (angle, f.transform_point(t.hook).distance(r.transform_point(t.bar)))
}

#[test]
fn winch_pulls_the_rear_home_in_and_snaps() {
    let mut a = app();
    ground(&mut a, 0.0);
    let (f, r) = caravan(&mut a, 0.0, 5.0, 1.2);
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 12.0);
    assert!(a.world().get::<Towed>(r).unwrap().tight(), "{:?}", a.world().get::<Towed>(r));
    assert!(tf(&a, f).translation.length() < 0.3, "передний уехал: {:?}", tf(&a, f).translation);
    let (angle, gap) = bend(&a, f, r);
    println!("сцепка: угол {angle:.1}°, зазор {gap:.3} м");
    assert!(gap < 0.03 && angle < 25.0);
}

#[test]
fn caravan_drives_turns_and_stops_as_one() {
    let mut a = app();
    ground(&mut a, 0.0);
    let (f, r) = caravan(&mut a, 0.0, 0.3, 0.0);
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 3.0);
    let mut worst = (0.0f32, 0.0f32);
    let mut run = |a: &mut App, input: DriveInput, secs: f32| {
        for _ in 0..(secs * 4.0) as usize {
            go(a, f, input, 0.25);
            let (b, g) = bend(a, f, r);
            worst = (worst.0.max(b), worst.1.max(g));
            assert!(upright(a, f) > 0.9 && upright(a, r) > 0.9, "лёг");
        }
        worst
    };
    run(&mut a, DriveInput { gas: 1.0, ..default() }, 12.0);
    let straight = v(&a, f).speed;
    let left = run(&mut a, DriveInput { gas: 0.6, steer: 1.0, ..default() }, 15.0);
    let w = run(&mut a, DriveInput { gas: 0.7, steer: -1.0, ..default() }, 15.0);
    println!("караван: {:.0} км/ч, угол до {:.0}°, зазор до {:.3} м, {left:?}", straight * 3.6, w.0, w.1);
    assert!(straight > 5.0 && w.0 < 15.0 && w.1 < 0.05);
    assert!((v(&a, f).speed - v(&a, r).speed).abs() < 3.0);
    go(&mut a, f, DriveInput { brake: 1.0, ..default() }, 8.0);
    assert!(v(&a, f).speed.abs() < 0.2 && v(&a, r).speed.abs() < 0.2, "{} {}", v(&a, f).speed, v(&a, r).speed);
}

#[test]
fn caravan_climbs_and_holds_on_a_slope() {
    let mut a = app();
    ground(&mut a, 6.0);
    let (f, r) = caravan(&mut a, 6.0, 0.3, 0.0);
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 3.0);
    let from = tf(&a, f).translation;
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 10.0);
    assert!(from.distance(tf(&a, f).translation) < 0.3, "сполз на {:.2}", from.distance(tf(&a, f).translation));
    go(&mut a, f, DriveInput { gas: 1.0, ..default() }, 10.0);
    println!("в горку 6°: {:.1} км/ч", v(&a, f).speed * 3.6);
    assert!(v(&a, f).speed > 2.0 && bend(&a, f, r).1 < 0.1);
}

#[test]
fn uncoupled_homes_go_their_own_ways() {
    let mut a = app();
    ground(&mut a, 0.0);
    let (f, r) = caravan(&mut a, 0.0, 0.3, 0.0);
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 3.0);
    go(&mut a, f, DriveInput { gas: 1.0, ..default() }, 4.0);
    let t = *a.world().get::<Towed>(r).unwrap();
    hitch::uncouple(&mut a.world_mut().commands(), r, &t);
    a.world_mut().flush();
    go(&mut a, f, DriveInput { gas: 1.0, ..default() }, 6.0);
    assert!(v(&a, f).speed > 4.0 && v(&a, r).speed.abs() < 0.2, "{} {}", v(&a, f).speed, v(&a, r).speed);
}

#[test]
fn caravan_turns_tight_when_slow_and_brakes_in_a_turn() {
    let mut a = app();
    ground(&mut a, 0.0);
    let (f, r) = caravan(&mut a, 0.0, 0.3, 0.0);
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 3.0);
    let start = tf(&a, f).translation;
    let (mut far, mut most) = (0.0f32, 0.0f32);
    for _ in 0..100 {
        let gas = if v(&a, f).speed < 3.0 { 0.6 } else { 0.0 };
        go(&mut a, f, DriveInput { gas, steer: 1.0, ..default() }, 0.25);
        far = far.max(start.distance(tf(&a, f).translation));
        most = most.max(bend(&a, f, r).0);
    }
    println!("разворот каравана: {far:.1} м, угол до {most:.0}°");
    assert!(far < 32.0 && far > 8.0 && most > 15.0 && most < 75.0);
    // разгон по прямой и тормоз в пол с вывернутым рулём
    go(&mut a, f, DriveInput { gas: 1.0, ..default() }, 9.0);
    go(&mut a, f, DriveInput { gas: 1.0, steer: 1.0, ..default() }, 1.5);
    let mut most = 0.0f32;
    for _ in 0..24 {
        go(&mut a, f, DriveInput { brake: 1.0, steer: 1.0, ..default() }, 0.25);
        most = most.max(bend(&a, f, r).0);
        assert!(upright(&a, f) > 0.9 && upright(&a, r) > 0.9);
    }
    println!("тормоз в повороте: угол до {most:.0}°");
    assert!(most < 40.0 && v(&a, f).speed.abs() < 0.3);
}

#[test]
fn three_homes_in_a_row() {
    let mut a = app();
    ground(&mut a, 0.0);
    let (f, r) = caravan(&mut a, 0.0, 0.3, 0.0);
    let last = car(&mut a, 0.0);
    let (lo, hi) = spec().ends();
    let (hook, bar) = (Vec3::new(lo - 1.25, hitch::BALL, 0.0), Vec3::new(hi + 1.25, hitch::BALL, 0.0));
    let rt = tf(&a, r);
    let back = Transform::from_translation(rt.translation + Vec3::X * (lo - hi - 2.8));
    let mut w = a.world_mut().entity_mut(last);
    w.insert((back, Position(back.translation), Rotation(back.rotation))).remove::<Driver>();
    hitch::couple(&mut a.world_mut().commands(), (r, &rt, hook), (last, &back, bar));
    a.world_mut().flush();
    go(&mut a, f, DriveInput { handbrake: true, ..default() }, 5.0);
    go(&mut a, f, DriveInput { gas: 1.0, ..default() }, 10.0);
    let fast = v(&a, f).speed;
    go(&mut a, f, DriveInput { gas: 0.7, steer: 0.8, ..default() }, 10.0);
    let bends = (bend(&a, f, r), bend(&a, r, last));
    println!("три дома: {:.0} км/ч, {bends:?}", fast * 3.6);
    assert!(fast > 5.0 && bends.0.0 < 20.0 && bends.1.0 < 20.0 && bends.1.1 < 0.05);
}

/// Дома сцепили на стоянке, поехали, встали намертво и снова поехали.
#[test]
fn caravan_survives_being_frozen() {
    let mut a = app();
    ground(&mut a, 0.0);
    let (f, r) = caravan(&mut a, 0.0, 0.05, 0.0);
    for round in 0..3 {
        for e in [f, r] {
            a.world_mut().entity_mut(e).insert(RigidBody::Static);
        }
        go(&mut a, f, default(), 0.5);
        for e in [f, r] {
            a.world_mut().entity_mut(e).insert(RigidBody::Dynamic).remove::<hitch::Resting>();
        }
        let from = tf(&a, r).translation.x;
        go(&mut a, f, DriveInput { gas: 1.0, ..default() }, 5.0);
        assert!(tf(&a, r).translation.x > from + 5.0, "круг {round}: задний не поехал");
        assert!(bend(&a, f, r).1 < 0.05);
        go(&mut a, f, DriveInput { brake: 1.0, ..default() }, 5.0);
        for e in [f, r] {
            a.world_mut().entity_mut(e).insert(hitch::Resting);
        }
        go(&mut a, f, DriveInput { brake: 1.0, handbrake: true, ..default() }, 0.2);
    }
}
