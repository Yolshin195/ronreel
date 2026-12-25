//! Телефон как предмет: корпус, экран, две камеры и штатив. Своего дизайна,
//! без марок. На экране — та же текстура, в которую снимает камера, поэтому
//! в мире видно ровно то, что видит объектив.

use bevy::prelude::*;

use super::{PhoneApp, Camcorder, Speaking};

/// Корпус: ширина, высота, толщина (крупнее настоящего, как и руки героев).
const BODY: Vec3 = Vec3::new(0.15, 0.29, 0.018);
/// Экран 9:16 внутри корпуса.
const SCREEN: Vec2 = Vec2::new(0.134, 0.238);

#[derive(Component)]
pub struct Phone;
/// Поворачивается, когда включают другую камеру.
#[derive(Component)]
pub struct Shell;
#[derive(Component)]
pub struct Screen {
    live: Handle<StandardMaterial>,
    home: Handle<StandardMaterial>,
}
#[derive(Component)]
pub struct Tripod;
/// Лампочка рядом с фронталкой и основной камерой: микрофон включён.
#[derive(Component)]
pub struct Tally(Handle<StandardMaterial>);
#[derive(Component)]
pub struct Mouth(pub String);

/// Собрать телефон и штатив.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    screen: Handle<Image>,
    eye: Vec3,
) {
    let mut mat = |c: (f32, f32, f32), rough: f32| {
        materials.add(StandardMaterial { base_color: Color::srgb(c.0, c.1, c.2), perceptual_roughness: rough, ..default() })
    };
    let (shell, bumper, glass) =
        (mat((0.10, 0.30, 0.33), 0.55), mat((0.93, 0.52, 0.20), 0.7), mat((0.03, 0.04, 0.06), 0.25));
    let (metal, ring, tally) =
        (mat((0.16, 0.17, 0.2), 0.6), mat((0.95, 0.90, 0.78), 0.5), mat((0.25, 0.05, 0.05), 0.5));
    // Экран светится сам и не меняет цвет от солнца.
    let live = materials.add(StandardMaterial {
        base_color_texture: Some(screen),
        unlit: true,
        ..default()
    });
    let home = materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.30, 0.42), unlit: true, ..default() });

    let part = |commands: &mut Commands, parent, mesh: Handle<Mesh>, m: &Handle<StandardMaterial>, t: Transform| {
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(m.clone()), t, ChildOf(parent))).id()
    };
    let root = commands.spawn((Phone, Transform::from_translation(eye), Visibility::default())).id();
    let body = commands.spawn((Shell, Transform::default(), Visibility::default(), ChildOf(root))).id();
    let disc = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let at = Transform::from_xyz;

    // Скруглённый корпус: крест из двух коробок и четыре угла.
    let r = 0.022;
    let round = |commands: &mut Commands, meshes: &mut Assets<Mesh>, size: Vec3, r: f32, m: &Handle<StandardMaterial>, z: f32| {
        let (a, b) = (meshes.add(Cuboid::new(size.x - 2.0 * r, size.y, size.z)), meshes.add(Cuboid::new(size.x, size.y - 2.0 * r, size.z)));
        part(commands, body, a, m, at(0.0, 0.0, z));
        part(commands, body, b, m, at(0.0, 0.0, z));
        let c = meshes.add(Cylinder::new(r, size.z));
        for (sx, sy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let t = at(sx * (size.x / 2.0 - r), sy * (size.y / 2.0 - r), z).with_rotation(disc);
            part(commands, body, c.clone(), m, t);
        }
    };
    // Чехол чуть шире корпуса, спинка и стекло — сзади (−Z) и спереди (+Z).
    round(commands, meshes, BODY, r, &bumper, 0.0);
    let inner = Vec3::new(BODY.x - 0.008, BODY.y - 0.008, 0.004);
    round(commands, meshes, inner, r - 0.003, &shell, -BODY.z / 2.0);
    round(commands, meshes, inner, r - 0.003, &glass, BODY.z / 2.0);

    // Экран: лицом в +Z.
    let quad = meshes.add(Rectangle::new(SCREEN.x, SCREEN.y));
    let screen = part(commands, body, quad, &live, at(0.0, -0.002, BODY.z / 2.0 + 0.0032));
    commands.entity(screen).insert(Screen { live: live.clone(), home });

    // Основная камера: одно большое «солнце» по центру сверху.
    let z = -BODY.z / 2.0 - 0.004;
    let big = meshes.add(Cylinder::new(0.034, 0.010));
    part(commands, body, big, &ring, at(0.0, 0.085, z).with_rotation(disc));
    let lens = meshes.add(Cylinder::new(0.024, 0.014));
    part(commands, body, lens, &glass, at(0.0, 0.085, z).with_rotation(disc));
    // Полоска-знак на спинке, чтобы телефон узнавался издалека.
    let stripe = meshes.add(Cuboid::new(0.07, 0.008, 0.002));
    for k in 0..3 {
        let w = 1.0 - 0.28 * k as f32;
        part(commands, body, stripe.clone(), &ring, at(0.0, -0.06 - 0.018 * k as f32, z + 0.001).with_scale(Vec3::new(w, 1.0, 1.0)));
    }
    // Фронталка и лампочки с обеих сторон.
    let dot = meshes.add(Sphere::new(0.005));
    part(commands, body, dot.clone(), &ring, at(0.0, BODY.y / 2.0 - 0.014, BODY.z / 2.0 + 0.002));
    for (x, y, z) in [(0.022, BODY.y / 2.0 - 0.014, BODY.z / 2.0 + 0.002), (0.045, 0.085, z)] {
        let l = part(commands, body, dot.clone(), &tally, at(x, y, z));
        commands.entity(l).insert(Tally(tally.clone()));
    }

    // Штатив: зажим и три ноги. Не наклоняется вместе с телефоном.
    let legs = commands.spawn((Tripod, Transform::from_translation(eye), Visibility::default())).id();
    let clamp = meshes.add(Cuboid::new(0.19, 0.026, 0.04));
    part(commands, legs, clamp, &metal, at(0.0, -BODY.y / 2.0 - 0.004, 0.0));
    let leg = meshes.add(Cylinder::new(0.013, 1.2));
    for k in 0..3 {
        let a = std::f32::consts::TAU * k as f32 / 3.0;
        let tilt = Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.2);
        let mid = Vec3::Y * (-BODY.y / 2.0) + tilt * Vec3::new(0.0, -0.6, 0.0);
        part(commands, legs, leg.clone(), &metal, Transform::from_translation(mid).with_rotation(tilt));
    }
}

/// Телефон там, где камера: сразу за объективом, поэтому сам себя не снимает.
#[allow(clippy::type_complexity)]
pub fn show(
    cam: Res<Camcorder>,
    mut phone: Query<(&mut Transform, &mut Visibility), (With<Phone>, Without<Tripod>, Without<Shell>)>,
    mut shell: Query<&mut Transform, (With<Shell>, Without<Phone>, Without<Tripod>)>,
    mut legs: Query<(&mut Transform, &mut Visibility), (With<Tripod>, Without<Phone>, Without<Shell>)>,
    mut screens: Query<(&Screen, &mut MeshMaterial3d<StandardMaterial>)>,
    tally: Query<&Tally>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lit: Local<Option<bool>>,
) {
    let look = Transform::from_translation(cam.eye).looking_at(cam.look, Vec3::Y);
    // Объектив: у основной камеры ниже края корпуса, у фронталки — у края.
    let (up, turn) = if cam.front { (BODY.y / 2.0 - 0.014, std::f32::consts::PI) } else { (0.085, 0.0) };
    let center = cam.eye + look.rotation * Vec3::new(0.0, -up, 0.035);
    for (mut t, mut v) in &mut phone {
        *t = Transform::from_translation(center).with_rotation(look.rotation);
        *v = if cam.pocket { Visibility::Hidden } else { Visibility::Inherited };
    }
    // Смена камеры — телефон поворачивают другой стороной, плавно.
    for mut t in &mut shell {
        t.rotation = t.rotation.slerp(Quat::from_rotation_y(turn), 0.25);
    }
    let on_tripod = cam.holder.is_none() && cam.mode != scene_core::CamMode::Fly;
    for (mut t, mut v) in &mut legs {
        let back = look.rotation * Vec3::Z;
        *t = Transform::from_translation(center).with_rotation(Quat::from_rotation_y(back.x.atan2(back.z)));
        *v = if on_tripod { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (s, mut m) in &mut screens {
        let want = if cam.app == PhoneApp::Camera { &s.live } else { &s.home };
        if m.0 != *want {
            m.0 = want.clone();
        }
    }
    // Красная лампочка горит, пока включён микрофон.
    let on = cam.mic().is_some();
    if *lit != Some(on) {
        *lit = Some(on);
        for t in &tally {
            if let Some(mut m) = materials.get_mut(&t.0) {
                m.emissive = if on { LinearRgba::rgb(9.0, 0.3, 0.2) } else { LinearRgba::BLACK };
            }
        }
    }
}

/// Рот тем, у кого тело без скелета (куб): открывается по громкости.
pub fn add_mouth(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, body: Entity, actor: &str) {
    commands.spawn((
        Mouth(actor.to_string()),
        Mesh3d(meshes.add(Sphere::new(0.5))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.05, 0.09, 0.12),
            perceptual_roughness: 0.6,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.08, 0.25).with_scale(Vec3::new(0.11, 0.012, 0.02)),
        ChildOf(body),
    ));
}

pub fn move_mouth(speaking: Res<Speaking>, mut q: Query<(&Mouth, &mut Transform)>) {
    for (m, mut t) in &mut q {
        let open = speaking.0.get(&m.0).copied().unwrap_or(0.0);
        t.scale = Vec3::new(0.11 - 0.03 * open, 0.012 + 0.1 * open, 0.02);
    }
}
