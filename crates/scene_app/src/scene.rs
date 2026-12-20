//! Сборка декорации из файла сцены (`assets/scenes/<имя>.ron`):
//! объекты, свет, камера, актёры. Модель из `assets/models/<имя>.glb`
//! подставляется, если файл есть; иначе рисуется фигура-заглушка.

use bevy::prelude::*;
use scene_core::{Format, Object, SceneDef, Shape, V3};
use std::collections::{HashMap, HashSet};

/// Имя актёра из сценария (`aleksey`, `cube`).
#[derive(Component)]
pub struct Actor(pub String);

/// Где актёр стоял в начале — для перезапуска.
#[derive(Component, Clone, Copy)]
pub struct InitialTransform(pub Transform);

/// Высота над корнем актёра, где рисовать реплику.
#[derive(Component, Clone, Copy)]
pub struct BubbleHeight(pub f32);

/// Камера смотрит на `target` с направления `dir` с расстояния `distance`.
#[derive(Component)]
pub struct CameraRig {
    pub target: Vec3,
    pub dir: Vec3,
    pub distance: f32,
    pub initial_distance: f32,
    pub initial_target: Vec3,
    /// Следить за актёром: цель камеры — у его головы.
    pub follow: Option<Entity>,
}

/// Запрос «следить за актёром» (действие `Follow`), применяется к камере.
#[derive(Component)]
pub struct FollowRequest(pub Option<Entity>);

/// Разметка карты для ходьбы (пустая, если в сцене её нет).
#[derive(Resource, Clone, Default)]
pub struct Nav(pub scene_core::nav::NavDef);

/// Описание сцены, формат кадра и модели, которых нет в библиотеке.
#[derive(Resource)]
pub struct SceneSpec {
    pub def: SceneDef,
    pub format: Format,
    pub missing_models: HashSet<String>,
}

/// Ресурсы для действий: имя актёра → сущность, шрифт, меши, материалы
/// карточек и заглушки «сцены в сцене».
#[derive(Resource)]
pub struct SceneAssets {
    pub actors: HashMap<String, Entity>,
    pub camera: Entity,
    pub font: Handle<Font>,
    pub card_mesh: Handle<Mesh>,
    pub card_material: Handle<StandardMaterial>,
    pub card_picked: Handle<StandardMaterial>,
    pub card_dimmed: Handle<StandardMaterial>,
    pub frame_material: Handle<StandardMaterial>,
    pub screen_material: Handle<StandardMaterial>,
    pub cube_mesh: Handle<Mesh>,
    pub sphere_mesh: Handle<Mesh>,
    pub capsule_mesh: Handle<Mesh>,
    pub aleksey_material: Handle<StandardMaterial>,
    pub skin_material: Handle<StandardMaterial>,
    pub cube_material: Handle<StandardMaterial>,
    pub ground_material: Handle<StandardMaterial>,
}

/// Раскладка действий под формат кадра: в вертикальном кадре карточки
/// столбиком, в горизонтальном — дугой.
#[derive(Resource, Clone)]
pub struct Layout {
    pub vertical: bool,
    /// Опорная точка для карточек (где стоит Алексей).
    pub anchor: Vec3,
    /// Куда выносится выбранная карточка.
    pub picked: Vec3,
    /// Где стоит экран «сцены в сцене».
    pub screen: Transform,
    /// Центр кучи недоделок (`SpawnPile` без `at`).
    pub pile: Vec3,
}

impl Layout {
    pub fn new(vertical: bool, anchor: Vec3) -> Self {
        if vertical {
            Self {
                vertical,
                anchor,
                picked: Vec3::new(0.0, 2.9, 1.3),
                screen: Transform::from_xyz(0.0, 4.3, -1.5),
                pile: Vec3::new(0.5, 0.0, -1.3),
            }
        } else {
            Self {
                vertical,
                anchor,
                picked: anchor + Vec3::new(0.2, 2.75, 0.4),
                screen: Transform::from_xyz(2.9, 2.0, -2.2)
                    .with_rotation(Quat::from_rotation_y(-0.3)),
                pile: anchor + Vec3::new(2.0, 0.0, -0.9),
            }
        }
    }

    /// Карточка `i` из `n`.
    pub fn card_position(&self, i: usize, n: usize) -> Vec3 {
        if self.vertical {
            Vec3::new(0.0, 4.9 - 0.75 * i as f32, -1.0)
        } else {
            let f = if n <= 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
            let angle = std::f32::consts::PI * (0.9 - 0.8 * f);
            self.anchor + Vec3::new(angle.cos() * 2.8, 1.2 + angle.sin() * 1.2, -1.2)
        }
    }
}

pub fn v3(v: V3) -> Vec3 {
    Vec3::new(v.0, v.1, v.2)
}

pub fn srgb(v: V3) -> Color {
    Color::srgb(v.0, v.1, v.2)
}

pub fn shape_mesh(shape: Shape) -> Mesh {
    match shape {
        Shape::Box { x, y, z } => Cuboid::new(x, y, z).into(),
        Shape::Sphere { radius } => Sphere::new(radius).mesh().ico(2).unwrap(),
        Shape::Capsule { radius, length } => Capsule3d::new(radius, length).into(),
        Shape::Cylinder { radius, height } => Cylinder::new(radius, height).into(),
        Shape::Cone { radius, height } => Cone { radius, height }.into(),
        Shape::Plane { width, depth } => Plane3d::default().mesh().size(width, depth).into(),
    }
}

pub fn object_transform(o: &Object) -> Transform {
    let (rx, ry, rz) = o.rotation;
    Transform::from_translation(v3(o.position))
        .with_rotation(Quat::from_euler(
            EulerRot::XYZ,
            rx.to_radians(),
            ry.to_radians(),
            rz.to_radians(),
        ))
        .with_scale(v3(o.scale))
}

/// Компоненты для объекта: модель glTF, если она есть в библиотеке,
/// иначе фигура-заглушка.
pub fn spawn_object(
    commands: &mut Commands,
    parent: Entity,
    o: &Object,
    spec: &SceneSpec,
    asset_server: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let t = object_transform(o);
    if let Some(model) = o.model.as_ref().filter(|m| !spec.missing_models.contains(*m)) {
        let root = commands.spawn((t, Visibility::default(), ChildOf(parent))).id();
        let (x, y, z) = o.shape.half_extents();
        let fit = o.fit.then(|| Vec3::new(x, y, z) * 2.0);
        crate::models::spawn_model(commands, asset_server, root, model, fit);
        return;
    }
    let emissive = o.emissive.map(|e| LinearRgba::rgb(e.0, e.1, e.2)).unwrap_or(LinearRgba::BLACK);
    commands.spawn((
        ChildOf(parent),
        Name::new(o.name.clone()),
        Mesh3d(meshes.add(shape_mesh(o.shape))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: srgb(o.color.rgb()),
            emissive,
            perceptual_roughness: 0.8,
            ..default()
        })),
        t,
    ));
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    spec: Res<SceneSpec>,
    editor: Option<Res<crate::editor::Editor>>,
) {
    let def = &spec.def;
    let format = spec.format;

    // Объекты декорации.
    let set_root = commands
        .spawn((Name::new(format!("scene:{}", def.name)), Transform::default(), Visibility::default()))
        .id();
    for o in &def.objects {
        spawn_object(&mut commands, set_root, o, &spec, &asset_server, &mut meshes, &mut materials);
    }

    // Свет.
    for light in &def.lights {
        match *light {
            scene_core::Light::Directional { illuminance, from, to, shadows, ref color } => {
                commands.spawn((
                    crate::look::sun(illuminance, color.rgb(), shadows),
                    Transform::from_translation(v3(from)).looking_at(v3(to), Vec3::Y),
                ));
            }
            scene_core::Light::Point { intensity, position, ref color, range } => {
                commands.spawn((
                    PointLight { intensity, color: srgb(color.rgb()), range, ..default() },
                    Transform::from_translation(v3(position)),
                ));
            }
        }
    }

    // Где кто сидит и парит — так же, как считает режиссёр.
    let director = scene_core::director::Director::new(def, format);
    commands.insert_resource(Nav(def.nav.clone().unwrap_or_default()));

    // Актёры: модель целиком или части-заглушки.
    let mut actors = HashMap::new();
    for (name, a) in &def.actors {
        let t = Transform::from_translation(v3(*a.spawn.get(format)))
            .with_rotation(Quat::from_rotation_y(a.yaw.to_radians()));
        let e = commands
            .spawn((
                Actor(name.clone()),
                crate::humanoid::Stance {
                    yaw: a.yaw.to_radians(),
                    sit: a.pose == scene_core::rig::Stance::Sit,
                    seat: director.actors.get(name).and_then(|p| p.seat.clone()),
                    hover: director.actors.get(name).map(|p| p.hover).unwrap_or(0.0),
                },
                InitialTransform(t),
                BubbleHeight(a.bubble_height),
                t,
                Visibility::default(),
            ))
            .id();
        let model = a.model.as_ref().filter(|m| !spec.missing_models.contains(*m));
        if let (Some(model), Some(_)) = (model, &a.rig) {
            // Модель со скелетом: позы движка двигают её кости (humanoid.rs).
            crate::models::spawn_model(&mut commands, &asset_server, e, model, None);
            commands.entity(e).insert(crate::humanoid::PendingSkin { parts: a.parts.clone() });
        } else if let Some(model) = model {
            // Готовая модель из библиотеки заменяет скелет и части.
            let o = Object {
                name: "model".into(),
                model: Some(model.clone()),
                shape: Shape::Sphere { radius: 0.5 },
                color: (1.0, 1.0, 1.0).into(),
                emissive: None,
                position: (0.0, 0.0, 0.0),
                rotation: (0.0, 0.0, 0.0),
                scale: (1.0, 1.0, 1.0),
                attach: None,
                fit: false,
            };
            spawn_object(&mut commands, e, &o, &spec, &asset_server, &mut meshes, &mut materials);
        } else {
            let joints = match &a.rig {
                Some(scene_core::Rig::Humanoid(look)) => {
                    crate::humanoid::spawn_humanoid(&mut commands, &mut meshes, &mut materials, e, look)
                }
                None => HashMap::new(),
            };
            // Актёр без скелета: части крепятся к «телу», которое оживляет alive.rs.
            if a.rig.is_none() {
                commands.entity(e).insert(crate::alive::Facing::default());
            }
            let root = if a.rig.is_none() {
                commands
                    .spawn((crate::alive::Body::default(), Transform::default(), Visibility::default(), ChildOf(e)))
                    .id()
            } else {
                e
            };
            for o in &a.parts {
                let parent = crate::humanoid::attach_parent(&joints, root, o);
                spawn_object(&mut commands, parent, o, &spec, &asset_server, &mut meshes, &mut materials);
            }
            if a.rig.is_some() {
                commands.entity(e).insert(crate::humanoid::rigged(joints));
            }
        }
        actors.insert(name.clone(), e);
    }

    // Камера.
    let view = std::env::var("SCENE_VIEW").ok();
    let cam = def.view(view.as_deref()).get(format);
    if let Some(sky) = &def.look.sky {
        crate::sky::spawn(&mut commands, &mut meshes, &mut materials, sky);
    }
    let (target, dir, distance) = (v3(cam.target), v3(cam.direction).normalize(), cam.distance);
    // Камера, которая только заливает поля вокруг кадра чёрным.
    if editor.is_some() {
        // С панелью редактора 2D-камера одна — панели (две 2D-камеры делят
        // одну текстуру, и чёрная заливка накрыла бы кадр). Поля заливает
        // пустая 3D-камера, которая ничего не рисует.
        commands.spawn((
            Camera3d::default(),
            Camera { order: -1, ..default() },
            bevy::camera::visibility::RenderLayers::none(),
            Msaa::Off,
        ));
    } else {
        commands.spawn((Camera2d, Camera { order: -1, ..default() }));
    }
    let bg = def.background;
    let camera = commands
        .spawn((
            Camera3d::default(),
            Camera {
                clear_color: ClearColorConfig::Custom(srgb(bg)),
                ..default()
            },
            IsDefaultUiCamera,
            Projection::Perspective(PerspectiveProjection {
                fov: cam.fov.unwrap_or(45.0).to_radians(),
                ..default()
            }),
            Transform::from_translation(target + dir * distance).looking_at(target, Vec3::Y),
            CameraRig { target, dir, distance, initial_distance: distance, initial_target: target, follow: None },
        ))
        .id();
    crate::look::apply_to_camera(&mut commands, camera, &def.look, bg);

    // Материалы и меши для действий (карточки, «сцена в сцене»).
    let mut mat = |c: Color, emissive: LinearRgba| {
        materials.add(StandardMaterial { base_color: c, emissive, perceptual_roughness: 0.8, ..default() })
    };
    let card_material = mat(Color::srgb(0.95, 0.93, 0.85), LinearRgba::BLACK);
    let card_picked = mat(Color::srgb(1.0, 0.86, 0.45), LinearRgba::rgb(1.1, 0.75, 0.25));
    let card_dimmed = mat(Color::srgb(0.35, 0.35, 0.38), LinearRgba::BLACK);
    let frame_material = mat(Color::srgb(0.1, 0.1, 0.1), LinearRgba::rgb(0.3, 0.6, 1.5));
    let screen_material = mat(Color::srgb(0.05, 0.06, 0.1), LinearRgba::BLACK);
    let aleksey_material = mat(Color::srgb(0.25, 0.4, 0.8), LinearRgba::BLACK);
    let skin_material = mat(Color::srgb(0.9, 0.75, 0.62), LinearRgba::BLACK);
    let cube_material = mat(Color::srgb(0.3, 0.95, 0.85), LinearRgba::rgb(0.4, 2.2, 1.9));
    let ground_material = mat(Color::srgb(0.18, 0.2, 0.26), LinearRgba::BLACK);
    let cube_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    commands.insert_resource(SceneAssets {
        actors,
        camera,
        font: asset_server.load("fonts/DejaVuSans.ttf"),
        card_mesh: cube_mesh.clone(),
        card_material,
        card_picked,
        card_dimmed,
        frame_material,
        screen_material,
        cube_mesh,
        sphere_mesh: meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
        capsule_mesh: meshes.add(Capsule3d::new(0.28, 0.8)),
        aleksey_material,
        skin_material,
        cube_material,
        ground_material,
    });
}

/// Ставит камеру по `CameraRig`: медленный наезд за ролик и лёгкое
/// покачивание, как у оператора; фокус — на цель камеры.
pub fn camera_rig(
    player: Res<crate::player::Player>,
    nav: Option<Res<Nav>>,
    followed: Query<&GlobalTransform, (With<Actor>, Without<CameraRig>)>,
    mut q: Query<(
        &mut CameraRig,
        &mut Transform,
        Option<&crate::look::Motion>,
        Option<(&crate::look::AutoFocus, &mut bevy::post_process::dof::DepthOfField)>,
    )>,
) {
    let t = player.time;
    let progress = (t / player.length.max(1e-3)).clamp(0.0, 1.0);
    for (mut rig, mut tr, motion, focus) in &mut q {
        if let Some(gt) = rig.follow.and_then(|e| followed.get(e).ok()) {
            let head = gt.translation() + Vec3::Y * 1.3;
            rig.target = rig.target.lerp(head, 0.12);
        }
        let mut dir = rig.dir;
        let mut distance = rig.distance;
        if let Some(m) = motion {
            distance *= 1.0 - m.0.push * scene_core::smoother(progress);
            // Две медленные синусоиды с несоизмеримыми периодами: движение
            // не повторяется и не похоже на маятник.
            let tau = std::f32::consts::TAU;
            let yaw = m.0.sway.to_radians() * (0.7 * (tau * t / 9.0).sin() + 0.3 * (tau * t / 5.3 + 1.0).sin());
            let pitch = m.0.sway.to_radians() * 0.35 * (tau * t / 7.1 + 2.0).sin();
            let right = Vec3::Y.cross(dir).normalize_or_zero();
            dir = Quat::from_axis_angle(right, pitch) * (Quat::from_rotation_y(yaw) * dir);
        }
        // В комнате (салон дома) камера не выходит за стены и потолок.
        let room = rig.follow.and(nav.as_ref().and_then(|n| n.0.room((rig.target.x, rig.target.z))));
        if let Some(room) = room {
            // в тесном салоне смотрим чуть сверху
            if dir.y < 0.55 {
                dir = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z) * 0.8 + Vec3::Y * 0.6;
                dir = dir.normalize();
            }
            let margin = 0.12;
            let mut d = distance;
            for _ in 0..40 {
                let p = rig.target + dir * d;
                let inside = p.x > room.area.min.0 + margin
                    && p.x < room.area.max.0 - margin
                    && p.z > room.area.min.1 + margin
                    && p.z < room.area.max.1 - margin
                    && p.y < room.ceiling - margin
                    && p.y > room.floor + 0.2;
                if inside || d < 0.4 {
                    break;
                }
                d *= 0.92;
            }
            distance = d;
        }
        *tr = Transform::from_translation(rig.target + dir * distance).looking_at(rig.target, Vec3::Y);
        if let Some((auto, mut dof)) = focus {
            dof.focal_distance = auto.0.unwrap_or(distance);
        }
    }
}
