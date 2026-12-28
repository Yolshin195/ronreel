//! Мир «сумерки»: карта из квадратов 64×64 м в стиле заставки игры.
//!
//! ```ignore
//! app.add_plugins(DuskWorldPlugin { root: "worlds/dusk".into() });
//! ```
//!
//! Плагин сам читает `<root>/dusk.world.ron`, модели и квадраты, ставит небо,
//! дымку, воду, огни и рассеянный свет от неба. Солнце (направленный свет) и
//! камеру даёт приложение. Когда всё стоит на местах, [`WorldReady`] — `true`.
//! Время качания травы и огня — в [`WorldTime`]: приложение может вести его само
//! (например, ровными шагами при записи видео).

pub mod def;
pub mod material;
pub mod road;

use bevy::asset::{embedded_asset, load_embedded_asset, RenderAssetUsages};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, VisibilityRange};
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh};
use bevy::light::{CascadeShadowConfigBuilder, EnvironmentMapLight, NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{MeshTag, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use std::collections::HashMap;

pub use def::{ChunkDef, Place, Style, WorldDef};
use material::{dusk_material, particle_mesh, DuskMaterial, DuskUniform, ParticleMaterial, SkyMaterial};

/// Ватты и сила солнца из Blender → люмены и люксы Bevy при обычной экспозиции (EV100 = 9.7).
pub const BLENDER_TO_BEVY: f32 = 1000.0;

/// Папка мира внутри assets.
pub struct DuskWorldPlugin {
    pub root: String,
}

/// Время мира в секундах. `manual` — ведёт приложение, иначе идёт само.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct WorldTime {
    pub t: f32,
    pub manual: bool,
}

/// Всё загружено и расставлено.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldReady(pub bool);

/// Предмет мира: имя модели из библиотеки.
#[derive(Component, Debug, Clone)]
pub struct Piece(pub String);

/// Квадрат карты: его можно убрать целиком вместе со всем, что на нём.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chunk(pub i32, pub i32);

/// Огонь: сила света дрожит вокруг `power`.
#[derive(Component)]
struct Flicker {
    power: f32,
    seed: f32,
}

#[derive(Component)]
struct SkyDome;

#[derive(Resource)]
struct Loading {
    root: String,
    world: Handle<WorldDef>,
    pieces: Handle<Gltf>,
    far: Handle<Gltf>,
    chunks: Vec<(Option<Chunk>, Handle<ChunkDef>, Option<Handle<Gltf>>)>,
    settle: u32,
}

/// Материалы и мелкие сетки мира.
#[derive(Resource, Clone)]
pub struct DuskAssets {
    pub material: Handle<DuskMaterial>,
    sky: Handle<SkyMaterial>,
    particles: [Handle<ParticleMaterial>; 3],
    style: Style,
    pieces: HashMap<String, Handle<Mesh>>,
}

impl DuskAssets {
    /// Сетка предмета из `pieces.glb`; незнакомая — пустая.
    pub fn piece(&self, name: &str) -> Handle<Mesh> {
        self.pieces.get(name).cloned().unwrap_or_default()
    }

    /// Вид мира, с которым он загружен.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Перекрасить небо и дымку: для мест со своим светом. Обратно — тем же
    /// вызовом со [`DuskAssets::style`] и нулём. `fade` — насколько облака
    /// растворились в небе, а дымка подступила ближе.
    pub fn restyle(&self, style: &Style, fade: f32, materials: &mut Assets<DuskMaterial>, skies: &mut Assets<SkyMaterial>) {
        let mut u = DuskUniform::new(style);
        u.a.w = fade;
        u.haze0.w = fade * 0.75;
        if let Some(mut m) = materials.get_mut(&self.material) {
            m.extension.dusk = u;
        }
        if let Some(mut m) = skies.get_mut(&self.sky) {
            m.dusk = u;
        }
    }

    /// Столб дыма: ширина и высота — масштаб сущности.
    pub fn smoke(&self, meshes: &mut Assets<Mesh>) -> impl Bundle + use<> {
        (Name::new("дым"), Mesh3d(meshes.add(particle_mesh(22, 1))), MeshMaterial3d(self.particles[0].clone()), NotShadowCaster, NoFrustumCulling)
    }
}

impl Plugin for DuskWorldPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "common.wesl");
        embedded_asset!(app, "dusk.wesl");
        embedded_asset!(app, "prepass.wesl");
        embedded_asset!(app, "sky.wesl");
        embedded_asset!(app, "particles.wesl");
        // общий файл формул держим загруженным всегда: на него ссылаются остальные
        let common: Handle<Shader> = load_embedded_asset!(app, "common.wesl");
        std::mem::forget(common);
        app.add_plugins((
            MaterialPlugin::<DuskMaterial>::default(),
            MaterialPlugin::<SkyMaterial>::default(),
            MaterialPlugin::<ParticleMaterial>::default(),
            ShaderTimePlugin,
        ))
        .init_asset::<WorldDef>()
        .init_asset::<ChunkDef>()
        .register_asset_loader(def::RonLoader::<WorldDef>::new("world.ron"))
        .register_asset_loader(def::RonLoader::<ChunkDef>::new("chunk.ron"))
        .init_resource::<road::Obstacles>()
        .init_resource::<WorldTime>()
        .init_resource::<WorldReady>();
        let root = self.root.clone();
        app.add_systems(Startup, move |mut commands: Commands, server: Res<AssetServer>| {
            commands.insert_resource(Loading {
                world: server.load(format!("{root}/dusk.world.ron")),
                pieces: server.load(format!("{root}/pieces.glb")),
                far: server.load(format!("{root}/far.glb")),
                chunks: Vec::new(),
                settle: 0,
                root: root.clone(),
            });
        })
        .add_systems(Update, (request_chunks, build, adopt_models, freeze_bounds, prepare_camera, prepare_sun).chain())
        .add_systems(Update, (advance, flicker, spin, road::drive).chain())
        .add_systems(PostUpdate, sky_follows_camera.before(TransformSystems::Propagate));
    }
}

/// Вместо всего мира — кусок: квадраты не дальше `radius` от `at` и горизонт.
/// Попутчиков нет: дорога обрывается. Положить до загрузки мира.
#[derive(Resource, Clone, Copy)]
pub struct Piecewise {
    pub at: Vec3,
    pub radius: f32,
}

impl Piecewise {
    pub fn holds(&self, (i, j): (i32, i32)) -> bool {
        let mid = Vec2::new((i as f32 + 0.5) * 64.0, -(j as f32 + 0.5) * 64.0);
        mid.distance(self.at.xz()) < self.radius
    }
}

/// Мир прочитан — просим его квадраты.
fn request_chunks(mut loading: Option<ResMut<Loading>>, worlds: Res<Assets<WorldDef>>, only: Option<Res<Piecewise>>, server: Res<AssetServer>) {
    let Some(l) = loading.as_mut() else { return };
    if !l.chunks.is_empty() {
        return;
    }
    let Some(w) = worlds.get(&l.world) else { return };
    let dir = format!("{}/chunks", l.root);
    let list: Vec<_> = w
        .chunks
        .iter()
        .filter(|c| only.as_ref().is_none_or(|o| o.holds(**c)))
        .map(|&(i, j)| (Some(Chunk(i, j)), server.load(format!("{dir}/{i}_{j}.chunk.ron")), Some(server.load(format!("{dir}/{i}_{j}.glb")))))
        .chain([(None, server.load(format!("{dir}/far.chunk.ron")), None)])
        .collect();
    l.chunks = list;
}

/// Подробности модели по дальности: сетка, откуда и докуда видна.
type Lods = Vec<(Handle<Mesh>, f32, f32)>;

fn lods(name: &str, meshes: &HashMap<String, Handle<Mesh>>) -> Lods {
    let get = |s: &str| meshes.get(&format!("{name}{s}")).cloned();
    if let (Some(hi), Some(mid), Some(lo)) = (get("_hi"), get("_mid"), get("_lo")) {
        return vec![(hi, 0.0, 60.0), (mid, 60.0, 330.0), (lo, 330.0, f32::MAX)];
    }
    if name.starts_with("tuft") {
        return get("").map(|m| (m, 0.0, 70.0)).into_iter().collect();
    }
    if name == "bush" || name == "rock" {
        return get("").map(|m| (m, 0.0, 260.0)).into_iter().collect();
    }
    match (get(""), get("_lo")) {
        (Some(m), Some(lo)) => vec![(m, 0.0, 110.0), (lo, 110.0, f32::MAX)],
        (Some(m), None) => vec![(m, 0.0, f32::MAX)],
        _ => vec![],
    }
}

fn range(from: f32, to: f32) -> Option<VisibilityRange> {
    if from == 0.0 && to == f32::MAX {
        return None;
    }
    // ступени сменяются растворением на последних 8% дальности
    let m = |d: f32| if d == 0.0 || d == f32::MAX { d..d } else { d * 0.92..d };
    Some(VisibilityRange { start_margin: m(from), end_margin: m(to), use_aabb: false })
}

#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    loading: Option<ResMut<Loading>>,
    server: Res<AssetServer>,
    (worlds, chunk_defs, gltfs, gltf_meshes): (Res<Assets<WorldDef>>, Res<Assets<ChunkDef>>, Res<Assets<Gltf>>, Res<Assets<GltfMesh>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<DuskMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
    mut parts: ResMut<Assets<ParticleMaterial>>,
    (mut ready, only): (ResMut<WorldReady>, Option<Res<Piecewise>>),
) {
    let Some(mut l) = loading else { return };
    if l.settle > 0 {
        // дать свету неба посчитаться и шейдерам собраться
        l.settle += 1;
        if l.settle > 12 {
            ready.0 = true;
            commands.remove_resource::<Loading>();
        }
        return;
    }
    if l.chunks.is_empty()
        || ![&l.pieces, &l.far].iter().all(|h| server.is_loaded_with_dependencies(*h))
        || !l.chunks.iter().all(|(_, d, g)| {
            server.is_loaded_with_dependencies(d) && g.as_ref().is_none_or(|g| server.is_loaded_with_dependencies(g))
        })
    {
        return;
    }
    let Some(world) = worlds.get(&l.world) else { return };
    let u = DuskUniform::new(&world.style);
    let mut assets = DuskAssets {
        material: materials.add(dusk_material(u)),
        sky: skies.add(SkyMaterial { dusk: u }),
        particles: [0.0, 1.0, 2.0].map(|k| parts.add(ParticleMaterial { dusk: u, what: Vec4::new(k, 0.0, 0.0, 0.0) })),
        style: world.style.clone(),
        pieces: HashMap::new(),
    };
    let mat = MeshMaterial3d(assets.material.clone());
    let named = |g: &Handle<Gltf>| -> HashMap<String, Handle<Mesh>> {
        gltfs
            .get(g)
            .into_iter()
            .flat_map(|g| &g.named_meshes)
            .filter_map(|(n, h)| Some((n.to_string(), gltf_meshes.get(h)?.primitives.first()?.mesh.clone())))
            .collect()
    };

    // Небо и всё далёкое.
    commands.spawn((
        Name::new("небо"),
        SkyDome,
        Mesh3d(meshes.add(Sphere::new(11_000.0).mesh().ico(5).expect("купол"))),
        MeshMaterial3d(assets.sky.clone()),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        NoFrustumCulling,
    ));
    for (name, mesh) in named(&l.far) {
        let mut e = commands.spawn((Name::new(name.clone()), Mesh3d(mesh), mat.clone(), Transform::default()));
        if name != "land" {
            e.insert(NotShadowCaster);
        }
    }

    // Библиотека предметов.
    let lib = named(&l.pieces);
    let smoke = meshes.add(particle_mesh(22, 1));
    let sparks = meshes.add(particle_mesh(46, 0));
    let flies = meshes.add(particle_mesh(40, 0));
    let mut cache: HashMap<String, Lods> = HashMap::new();

    for (chunk, def, glb) in &l.chunks {
        let root = commands.spawn((Transform::default(), Visibility::default())).id();
        if let Some(c) = chunk {
            commands.entity(root).insert((*c, Name::new(format!("квадрат {} {}", c.0, c.1))));
        }
        for (name, mesh) in glb.iter().flat_map(&named) {
            let mut e = commands.spawn((Name::new(name.clone()), Mesh3d(mesh), mat.clone(), Transform::default(), ChildOf(root)));
            if name == "grass" {
                e.insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: 150.0..170.0, use_aabb: true });
            }
        }
        let Some(def) = chunk_defs.get(def) else { continue };
        for def::Item(name, x, y, z, yaw, size, tint) in &def.items {
            let levels = cache.entry(name.clone()).or_insert_with(|| lods(name, &lib));
            if levels.is_empty() {
                warn!("нет модели «{name}» в pieces.glb");
                continue;
            }
            let t = Transform::from_xyz(*x, *y, *z).with_rotation(Quat::from_rotation_y(yaw.to_radians())).with_scale(Vec3::splat(*size));
            let tag = MeshTag::new((tint * 128.0).round().clamp(1.0, 255.0) as u32);
            for (mesh, from, to) in levels.iter() {
                let mut e = commands.spawn((Piece(name.clone()), Mesh3d(mesh.clone()), mat.clone(), t, tag.clone(), ChildOf(root)));
                if let Some(r) = range(*from, *to) {
                    e.insert(r);
                }
                if name == "mill_blades" {
                    e.insert(Spin { from: t.rotation, speed: 0.35 });
                }
            }
        }
        for (i, f) in def.fires.iter().enumerate() {
            let power = f.power * BLENDER_TO_BEVY;
            let near = f.size <= 1.2;
            commands.spawn((
                PointLight { color: Color::linear_rgb(1.0, 0.43, 0.13), intensity: power, range: if near { 22.0 } else { (f.power / 12.0).sqrt() }, radius: 0.12, shadow_maps_enabled: near, ..default() },
                Flicker { power, seed: f.at.x * 3.7 + i as f32 * 1.9 },
                Transform::from_translation(f.at + Vec3::Y * 0.72 * f.size),
                ChildOf(root),
            ));
            let t = Transform::from_translation(f.at).with_scale(Vec3::splat(f.size));
            if let Some(m) = lib.get("flames") {
                commands.spawn((Name::new("пламя"), Mesh3d(m.clone()), mat.clone(), t, NotShadowCaster, ChildOf(root)));
            }
            if near {
                commands.spawn((Name::new("искры"), Mesh3d(sparks.clone()), MeshMaterial3d(assets.particles[1].clone()), t, NotShadowCaster, NoFrustumCulling, ChildOf(root)));
                commands.spawn((Name::new("светлячки"), Mesh3d(flies.clone()), MeshMaterial3d(assets.particles[2].clone()), Transform::from_translation(f.at).with_scale(Vec3::new(9.0, 2.6, 9.0)), NotShadowCaster, NoFrustumCulling, ChildOf(root)));
            }
        }
        for p in &def.lamps {
            commands.spawn((
                PointLight { color: Color::linear_rgb(p.color.0, p.color.1, p.color.2), intensity: p.power * BLENDER_TO_BEVY, range: p.range, radius: 0.1, ..default() },
                Transform::from_translation(p.at),
                ChildOf(root),
            ));
        }
        for s in &def.smokes {
            commands.spawn((
                Name::new("дым"),
                Mesh3d(smoke.clone()),
                MeshMaterial3d(assets.particles[0].clone()),
                Transform::from_translation(s.at).with_scale(Vec3::new(s.width, s.height, s.width)),
                NotShadowCaster,
                NoFrustumCulling,
                ChildOf(root),
            ));
        }
    }
    let ring = road::Road::new(&world.road).with_lane(&world.lane);
    for (name, at, speed) in world.traffic.iter().filter(|_| only.is_none()) {
        let Some(mesh) = lib.get(name) else { continue };
        road::spawn(&mut commands, mesh.clone(), mat.clone(), at * ring.length, *speed);
    }
    commands.insert_resource(ring);
    assets.pieces = lib;
    commands.insert_resource(assets);
    l.settle = 1;
}

/// Чужие модели (дома, вещи, машины) с материалами `matte` и `glow` из glTF
/// получают материал мира: тот же свет, та же дымка, те же общие пачки.
/// Стекло и подложенные тени остаются как в файле.
fn adopt_models(
    mut commands: Commands,
    assets: Option<Res<DuskAssets>>,
    models: Query<(Entity, &GltfMaterialName, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut clear: Local<Option<Handle<StandardMaterial>>>,
    mut glowing: Local<HashMap<AssetId<Mesh>, Handle<Mesh>>>,
) {
    let Some(assets) = assets else { return };
    for (e, name, mesh, mat_of) in &models {
        let mat = MeshMaterial3d(assets.material.clone());
        match name.0.as_str() {
            "matte" => {
                commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(mat);
            }
            "glow" => {
                let own = match glowing.get(&mesh.id()) {
                    Some(h) => h.clone(),
                    None => {
                        let Some(m) = meshes.get(mesh).cloned() else { continue };
                        let h = meshes.add(with_kind(m, 2.0));
                        glowing.insert(mesh.id(), h.clone());
                        h
                    }
                };
                commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert((mat, Mesh3d(own), NotShadowCaster));
            }
            // стекло почти прозрачное: вечером снаружи видно тёплый салон
            "glass" => {
                let glass = clear.get_or_insert_with(|| {
                    plain.add(StandardMaterial {
                        base_color: Color::srgba(1.0, 0.86, 0.66, 0.05),
                        perceptual_roughness: 0.1,
                        reflectance: 0.22,
                        alpha_mode: AlphaMode::Blend,
                        double_sided: true,
                        cull_mode: None,
                        ..default()
                    })
                });
                if mat_of.id() != glass.id() {
                    commands.entity(e).insert((MeshMaterial3d(glass.clone()), NotShadowCaster));
                }
            }
            _ => {}
        }
    }
}

/// Сетки мира не меняются, а Bevy каждый кадр перепроверяет границы у всех
/// десятков тысяч предметов. Посчитал один раз — больше не проверяй.
fn freeze_bounds(mut commands: Commands, new: Query<Entity, (With<Mesh3d>, With<Aabb>, Without<NoAutoAabb>)>) {
    for e in &new {
        commands.entity(e).insert(NoAutoAabb);
    }
}

/// Вид поверхности в альфу цвета вершин (см. `dusk.wesl`).
fn with_kind(mut mesh: Mesh, kind: f32) -> Mesh {
    let a = 1.0 - kind / 16.0;
    match mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(v)) => v.iter_mut().for_each(|c| c[3] = a),
        Some(VertexAttributeValues::Unorm8x4(v)) => v.iter_mut().for_each(|c| c[3] = (a * 255.0).round() as u8),
        Some(VertexAttributeValues::Unorm16x4(v)) => v.iter_mut().for_each(|c| c[3] = (a * 65535.0).round() as u16),
        _ => {}
    }
    mesh
}

/// Свет неба на камере, дальняя граница видимости — за горы.
fn prepare_camera(
    mut commands: Commands,
    assets: Option<Res<DuskAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut cams: Query<(Entity, &mut Projection), (With<Camera3d>, Without<EnvironmentMapLight>)>,
) {
    let Some(assets) = assets else { return };
    for (e, mut p) in &mut cams {
        if let Projection::Perspective(p) = p.as_mut() {
            p.far = 20_000.0;
        }
        commands.entity(e).insert(EnvironmentMapLight {
            diffuse_map: images.add(sky_cubemap(&assets.style, 1)),
            specular_map: images.add(sky_cubemap(&assets.style, 5)),
            intensity: BLENDER_TO_BEVY,
            ..default()
        });
    }
}

/// Тени солнца на всю карту: четыре ступени от травы под ногами до леса.
#[derive(Component)]
struct SunReady;

fn prepare_sun(
    mut commands: Commands,
    assets: Option<Res<DuskAssets>>,
    suns: Query<(Entity, &DirectionalLight), Without<SunReady>>,
) {
    if assets.is_none() {
        return;
    }
    for (e, sun) in &suns {
        let mut c = commands.entity(e);
        c.insert(SunReady);
        if sun.shadow_maps_enabled {
            c.insert(CascadeShadowConfigBuilder { num_cascades: 4, first_cascade_far_bound: 16.0, maximum_distance: 620.0, ..default() }.build());
        }
    }
}

/// Кубическая карта рассеянного света неба, посчитанная один раз на процессоре
/// (не нужны вычислительные шейдеры, поэтому годится и для браузера).
/// `mips == 1` — рассеянный свет: среднее по полусфере с косинусом. Иначе —
/// отражения: каждая следующая ступень размытее.
fn sky_cubemap(style: &Style, mips: u32) -> Image {
    const N: u32 = 16;
    let ground = style.ground.linear();
    // оси кубической карты у Bevy левые: Z наоборот
    let dir = |face: u32, x: u32, y: u32, n: u32| {
        let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
        let v = 1.0 - (y as f32 + 0.5) / n as f32 * 2.0;
        let d = match face {
            0 => Vec3::new(1.0, v, -u),
            1 => Vec3::new(-1.0, v, u),
            2 => Vec3::new(u, 1.0, -v),
            3 => Vec3::new(u, -1.0, v),
            4 => Vec3::new(u, v, 1.0),
            _ => Vec3::new(-u, v, -1.0),
        };
        // телесный угол пикселя ~ 1/|d|³
        let w = d.length().powi(-3);
        let d = d.normalize();
        (Vec3::new(d.x, d.y, -d.z), w)
    };
    let sky: Vec<(Vec3, Vec3, f32)> = (0..6)
        .flat_map(|f| (0..N * N).map(move |i| (f, i % N, i / N)))
        .map(|(f, x, y)| {
            let (d, w) = dir(f, x, y, N);
            (d, style.sky_color(d).lerp(ground, (-d.y * 8.0).clamp(0.0, 1.0)), w)
        })
        .collect();
    let blur = |n: Vec3, power: f32| {
        let (mut c, mut sum) = (Vec3::ZERO, 0.0);
        for (d, col, w) in &sky {
            let k = n.dot(*d).max(0.0).powf(power) * w;
            c += *col * k;
            sum += k;
        }
        c / sum.max(1e-6)
    };
    let mut data = Vec::new();
    for face in 0..6 {
        for m in 0..mips {
            let n = N >> m;
            let power = if mips == 1 { 1.0 } else { 160.0 / 4f32.powi(m as i32) };
            for i in 0..n * n {
                let c = blur(dir(face, i % n, i / n, n).0, power.max(1.0));
                for k in [c.x, c.y, c.z, 1.0] {
                    data.extend_from_slice(&half_bits(k).to_le_bytes());
                }
            }
        }
    }
    let mut image = Image::new_uninit(
        Extent3d { width: N, height: N, depth_or_array_layers: 6 },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = mips;
    image.data = Some(data);
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

/// f32 → f16 для неотрицательных чисел обычного размера.
fn half_bits(v: f32) -> u16 {
    if v < 6.2e-5 {
        return 0;
    }
    let b = v.min(65_000.0).to_bits();
    ((((b >> 23) & 0xff) as i32 - 127 + 15) as u16) << 10 | ((b >> 13) & 0x3ff) as u16
}

fn sky_follows_camera(cams: Query<(&GlobalTransform, &Camera), With<Camera3d>>, mut dome: Query<&mut Transform, With<SkyDome>>) {
    let Some((c, _)) = cams.iter().max_by_key(|(_, c)| c.order) else { return };
    for mut t in &mut dome {
        t.translation = c.translation();
    }
}

fn advance(mut w: ResMut<WorldTime>, time: Res<Time>) {
    if !w.manual {
        w.t += time.delta_secs();
    }
}

/// Крутится вокруг своей оси -Z (крылья мельницы), радиан в секунду.
#[derive(Component)]
struct Spin {
    from: Quat,
    speed: f32,
}

fn spin(w: Res<WorldTime>, mut q: Query<(&Spin, &mut Transform)>) {
    for (s, mut t) in &mut q {
        t.rotation = s.from * Quat::from_rotation_z(s.speed * w.t);
    }
}

/// Время мира для шейдеров. Едет через общее `globals.time`, а не через
/// материал: тронутый материал Bevy каждый кадр перепроверял бы у всех предметов.
#[derive(Resource, Clone, Copy, Default)]
struct ShaderTime(f32);

struct ShaderTimePlugin;

impl Plugin for ShaderTimePlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .init_resource::<ShaderTime>()
            .add_systems(ExtractSchedule, |mut t: ResMut<ShaderTime>, w: Extract<Res<WorldTime>>| t.0 = w.t)
            .add_systems(
                Render,
                (|t: Res<ShaderTime>, mut time: ResMut<Time>| {
                    let mut own = Time::default();
                    own.advance_to(std::time::Duration::from_secs_f32(t.0.max(0.0)));
                    *time = own;
                })
                .in_set(RenderSystems::PrepareAssets),
            );
    }
}

fn flicker(w: Res<WorldTime>, mut q: Query<(&Flicker, &mut PointLight)>) {
    for (f, mut l) in &mut q {
        let t = w.t + f.seed;
        l.intensity = f.power * (1.0 + 0.10 * (t * 9.0).sin() * (t * 3.1).sin() + 0.07 * (t * 14.7 + 1.0).sin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> WorldDef {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/worlds/dusk/dusk.world.ron");
        ron::from_str(&std::fs::read_to_string(p).expect("мир на месте")).expect("RON разбирается")
    }

    #[test]
    fn world_file_is_complete() {
        let w = world();
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/worlds/dusk/chunks"));
        assert!(w.chunks.len() > 50);
        for (i, j) in &w.chunks {
            assert!(dir.join(format!("{i}_{j}.glb")).exists());
            let text = std::fs::read_to_string(dir.join(format!("{i}_{j}.chunk.ron"))).unwrap();
            ron::from_str::<ChunkDef>(&text).unwrap();
        }
        for p in ["fire", "traveller", "station", "town", "camp"] {
            assert!(w.places.contains_key(p), "нет места {p}");
        }
    }

    #[test]
    fn road_is_a_loop_without_steep_climbs() {
        let r = world().road;
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            let flat = Vec2::new(b.x - a.x, b.z - a.z).length();
            assert!(flat > 0.5 && flat < 12.0, "разрыв дороги {flat}");
            assert!(((b.y - a.y) / flat).abs() < 0.14);
        }
    }

    #[test]
    fn sky_is_warm_by_the_sun_and_blue_above() {
        let s = world().style;
        let sun = s.sky_color(s.sun_dir());
        let top = s.sky_color(Vec3::Y);
        assert!(sun.x > sun.z * 2.0 && top.z > top.x);
    }

    #[test]
    fn half_floats() {
        assert_eq!(half_bits(1.0), 0x3c00);
        assert_eq!(half_bits(0.5), 0x3800);
        assert_eq!(half_bits(0.0), 0);
    }
}
