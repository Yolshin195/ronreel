//! Дома и лагерь в мире: модели, столкновения, двери, свет, места.

use avian3d::prelude::*;
use bevy::asset::{io::Reader, AssetLoader, LoadContext};
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::{WorldAssetRoot, WorldInstanceReady};

use crate::data::*;
use crate::physics::*;

pub fn v(p: V3) -> Vec3 {
    Vec3::new(p.0, p.1, p.2)
}

/// Текст RON как ассет: одинаково читается с диска и по сети в браузере.
#[derive(Asset, TypePath)]
pub struct RonText(pub String);

#[derive(Default, TypePath)]
struct RonLoader;

impl AssetLoader for RonLoader {
    type Asset = RonText;
    type Settings = ();
    type Error = std::io::Error;
    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<RonText, std::io::Error> {
        let mut b = Vec::new();
        reader.read_to_end(&mut b).await?;
        String::from_utf8(b).map(RonText).map_err(std::io::Error::other)
    }
    fn extensions(&self) -> &[&str] {
        &["ron"]
    }
}

/// Корень дома: тело физики, его дети — кузов, мебель, свет.
#[derive(Component)]
pub struct Home(pub HomeDef);

/// То, к чему можно подойти и нажать E.
#[derive(Component, Clone, Debug)]
pub enum Spot {
    Seat(SeatDef),
    Door(Entity),
    Toggle(Entity),
    /// Кнопка с этой подписью: нажатие приходит как [`Pressed`]. Без подписи её нет.
    Button(String),
}

/// У этой кнопки ([`Spot::Button`]) нажали E.
#[derive(Message, Debug, Clone, Copy)]
pub struct Pressed(pub Entity);

#[derive(Component)]
pub struct Reach(pub f32);

/// Тент: сложен или выдвинут.
#[derive(Component)]
pub struct Toggle {
    pub def: ToggleDef,
    pub open: bool,
    /// Насколько выдвинут, 0..1.
    pub t: f32,
    pub nodes: Option<(Entity, Entity)>,
}

/// Руль, который крутится; хранит поворот покоя.
#[derive(Component)]
pub struct SteeringWheel {
    pub rest: Quat,
    pub angle: f32,
}

/// Падающая вещь: её можно взять в руки.
#[derive(Component)]
pub struct LooseItem;

/// Сколько моделей ждём и сколько уже в мире.
#[derive(Resource, Default)]
pub struct Loading {
    pub total: usize,
    pub ready: usize,
    pub spawned: bool,
}

impl Loading {
    pub fn done(&self) -> bool {
        self.spawned && self.ready >= self.total
    }
}

/// Какой лагерь грузить и откуда.
#[derive(Resource, Clone)]
pub struct CampSource {
    pub dir: String,
    pub camp: String,
}

#[derive(Resource, Default)]
struct Texts {
    camp: Handle<RonText>,
    items: Handle<RonText>,
    homes: Vec<Handle<RonText>>,
}

#[derive(Resource)]
pub struct Spawned(pub CampDef);

pub struct HomePlugin(pub CampSource);

/// Общее для всех мест: чтение RON, двери и руль у загруженных моделей, тенты.
/// [`HomePlugin`] ставит его сам. Нужен отдельно, если дома ставит другой крейт.
pub struct HomeCorePlugin;

impl Plugin for HomeCorePlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<RonText>()
            .init_asset_loader::<RonLoader>()
            .init_resource::<Loading>()
            .add_systems(Update, (move_toggles, brighten_glow))
            .add_observer(on_model_ready);
    }
}

impl Plugin for HomePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HomeCorePlugin>() {
            app.add_plugins(HomeCorePlugin);
        }
        app.insert_resource(self.0.clone())
            .init_resource::<Texts>()
            .add_systems(Startup, |s: Res<AssetServer>, src: Res<CampSource>, mut t: ResMut<Texts>| {
                t.camp = s.load(format!("{}/{}.ron", src.dir, src.camp));
                t.items = s.load(format!("{}/items.ron", src.dir));
            })
            .add_systems(Update, spawn_camp.run_if(|l: Res<Loading>| !l.spawned));
    }
}

fn spawn_camp(
    mut commands: Commands,
    server: Res<AssetServer>,
    src: Res<CampSource>,
    texts: Res<Assets<RonText>>,
    mut t: ResMut<Texts>,
    mut loading: ResMut<Loading>,
) {
    let (Some(camp), Some(items)) = (texts.get(&t.camp), texts.get(&t.items)) else { return };
    let fail = |e: String| -> ! { panic!("{e}") };
    let camp: CampDef = parse("camp.ron", &camp.0).unwrap_or_else(|e| fail(e));
    if t.homes.is_empty() && !camp.homes.is_empty() {
        t.homes = camp.homes.iter().map(|h| server.load(format!("{}/{}.ron", src.dir, h.home))).collect();
        return;
    }
    let homes: Vec<_> = t.homes.iter().filter_map(|h| texts.get(h)).collect();
    if homes.len() < camp.homes.len() {
        return;
    }
    let lib: ItemLib = parse("items.ron", &items.0).unwrap_or_else(|e| fail(e));
    let homes = camp.homes.iter().zip(homes).map(|(at, t)| parse(&at.home, &t.0).unwrap_or_else(|e| fail(e))).collect();
    let mut s = Spawner { server: &server, dir: &src.dir, lib: &lib, count: 0 };

    // земля и лагерь
    if camp.terrain.is_empty() && !camp.ground.is_empty() {
        commands.spawn((Name::new("ground"), ground(Collider::half_space(Vec3::Y)), Transform::default()));
    }
    s.place(&mut commands, "camp", &camp, homes, Transform::default());
    loading.total += s.count;
    loading.spawned = true;
    commands.insert_resource(Spawned(camp));
}

/// Коробки столкновений под телом `body`.
pub fn boxes(commands: &mut Commands, body: Entity, list: &[(V3, V3)]) {
    for (c, size) in list {
        commands.spawn((house_part(v(*size)), Transform::from_translation(v(*c)), ChildOf(body)));
    }
}

fn seats(commands: &mut Commands, body: Entity, list: &[SeatDef]) {
    for seat in list {
        commands.spawn((
            Name::new(format!("seat_{}", seat.key)),
            Spot::Seat(seat.clone()),
            Reach(seat.reach),
            Transform::from_translation(v(seat.at)),
            Visibility::default(),
            ChildOf(body),
        ));
    }
}

/// Ставит в мир модели, свет, предметы и дома.
pub struct Spawner<'a> {
    pub server: &'a AssetServer,
    /// Папка с домами внутри assets.
    pub dir: &'a str,
    pub lib: &'a ItemLib,
    /// Сколько моделей поставлено: столько раз придёт `WorldInstanceReady`.
    pub count: usize,
}

impl Spawner<'_> {
    /// Поставить место целиком: землю, постройки, предметы и дома. `at` —
    /// куда попадёт начало координат места. Возвращает корень и дома.
    pub fn place(&mut self, commands: &mut Commands, name: &str, camp: &CampDef, homes: Vec<HomeDef>, at: Transform) -> (Entity, Vec<Entity>) {
        let root = commands.spawn((Name::new(name.to_string()), house_body(false), at)).id();
        let land = (!camp.ground.is_empty()).then(|| self.model(commands, root, &camp.ground, Transform::default()));
        if let Some(land) = land.filter(|_| !camp.terrain.is_empty()) {
            commands.entity(land).insert(
                ColliderConstructorHierarchy::new(None)
                    .with_constructor_for_name(&camp.terrain, ColliderConstructor::TrimeshFromMesh)
                    .with_layers_for_name(&camp.terrain, Layer::World.group()),
            );
        }
        boxes(commands, root, &camp.colliders);
        self.lights(commands, root, &camp.lights);
        seats(commands, root, &camp.seats);
        for i in &camp.items {
            self.item(commands, root, at, i);
        }
        let homes = camp
            .homes
            .iter()
            .zip(homes)
            .map(|(h, def)| self.home(commands, def, at * Transform::from_translation(v(h.at)).with_rotation(Quat::from_rotation_y(h.yaw.to_radians()))))
            .collect();
        (root, homes)
    }

    pub fn model(&mut self, commands: &mut Commands, parent: Entity, path: &str, tf: Transform) -> Entity {
        self.count += 1;
        let h = self.server.load(GltfAssetLabel::Scene(0).from_asset(format!("{}/{path}.glb", self.dir)));
        commands.spawn((WorldAssetRoot(h), tf, ChildOf(parent))).id()
    }

    fn lights(&self, commands: &mut Commands, parent: Entity, list: &[LightDef]) {
        for l in list {
            commands.spawn((
                PointLight {
                    color: Color::linear_rgb(l.color.0, l.color.1, l.color.2),
                    intensity: l.power,
                    range: l.range,
                    radius: 0.06,
                    shadow_maps_enabled: l.shadow,
                    ..default()
                },
                Transform::from_translation(v(l.at)),
                ChildOf(parent),
            ));
        }
    }

    fn item(&mut self, commands: &mut Commands, body: Entity, body_tf: Transform, i: &ItemAt) {
        let Some(def) = self.lib.get(&i.model) else {
            warn!("нет предмета {} в items.ron", i.model);
            return;
        };
        let tf = Transform::from_translation(v(i.at)).with_rotation(Quat::from_rotation_y(i.yaw.to_radians()));
        let path = format!("items/{}", i.model);
        if let Some((shape, mass)) = def.loose {
            let s = def.cols.first().map(|c| v(c.1)).unwrap_or(Vec3::splat(0.1));
            let c = match shape {
                Shape::Box => Collider::cuboid(s.x, s.y, s.z),
                Shape::Ball => Collider::sphere(s.max_element() / 2.0),
                Shape::Cyl => Collider::cylinder(s.x / 2.0, s.y),
            };
            let e = commands
                .spawn((Name::new(i.model.clone()), LooseItem, loose(c, mass), TransformInterpolation, body_tf * tf, Visibility::default()))
                .id();
            self.model(commands, e, &path, Transform::default());
            return;
        }
        let e = commands.spawn((Name::new(i.model.clone()), tf, Visibility::default(), ChildOf(body))).id();
        self.model(commands, e, &path, Transform::default());
        self.lights(commands, e, &def.lights);
        boxes(commands, e, &def.cols);
    }

    pub fn home(&mut self, commands: &mut Commands, def: HomeDef, tf: Transform) -> Entity {
        let body = commands.spawn((Name::new(def.name.clone()), house_body(false), tf)).id();
        boxes(commands, body, &def.colliders);
        self.lights(commands, body, &def.lights);
        seats(commands, body, &def.seats);
        for d in &def.doors {
            let door = self.door(commands, body, tf, d);
            commands.spawn((
                Spot::Door(door),
                Reach(1.7),
                Transform::from_translation(v(d.hinge) + v(d.leaf)),
                ChildOf(body),
            ));
        }
        for t in &def.toggles {
            let e = commands
                .spawn((
                    Toggle { open: t.start_open, t: if t.start_open { 1.0 } else { 0.0 }, nodes: None, def: t.clone() },
                    Reach(2.2),
                    Transform::from_translation(v(t.at)),
                    ChildOf(body),
                ))
                .id();
            commands.entity(e).insert(Spot::Toggle(e));
        }
        for i in &def.items {
            self.item(commands, body, tf, i);
        }
        for f in &def.fittings {
            self.model(commands, body, f, Transform::default());
        }
        let shell = self.model(commands, body, &format!("shells/{}", def.shell), Transform::default());
        commands.entity(shell).insert(Shell(body));
        commands.entity(body).insert(Home(def));
        body
    }

    /// Дверь дома: петля и полотно. К ней ещё нужен [`Spot::Door`].
    pub fn door(&mut self, commands: &mut Commands, body: Entity, tf: Transform, d: &DoorDef) -> Entity {
        let door = spawn_door(commands, body, tf, v(d.hinge), v(d.leaf), v(d.size), d.angle);
        commands.entity(door).insert((Name::new(format!("door:{}", d.label)), DoorNode(d.node.clone(), body)));
        if !d.model.is_empty() {
            self.model(commands, door, &format!("items/{}", d.model), Transform::default());
        }
        door
    }
}

/// Какой узел кузова повесить на эту дверь.
#[derive(Component)]
struct DoorNode(String, Entity);

/// Кузов: модель и дом, чей он.
#[derive(Component)]
pub struct Shell(pub Entity);

/// Модель появилась. У кузова находим узлы: дверь, руль, тент.
fn on_model_ready(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    mut loading: ResMut<Loading>,
    shells: Query<&Shell>,
    children: Query<&Children>,
    names: Query<(&Name, &Transform)>,
    doors: Query<(Entity, &DoorNode)>,
    mut toggles: Query<(&mut Toggle, &ChildOf)>,
    people: Query<(), With<crate::figure::FigureModel>>,
) {
    if people.contains(ready.entity) {
        return; // люди не часть лагеря: его готовность их не ждёт
    }
    loading.ready += 1;
    if loading.done() {
        info!("готово: {} моделей", loading.total);
    }
    let Ok(shell) = shells.get(ready.entity) else { return };
    for e in children.iter_descendants(ready.entity) {
        let Ok((name, tf)) = names.get(e) else { continue };
        for (door, node) in &doors {
            if node.1 == shell.0 && !node.0.is_empty() && node.0 == name.as_str() {
                commands.entity(e).insert((ChildOf(door), Transform::default()));
            }
        }
        if name.as_str() == "steering_wheel" {
            commands.entity(e).insert(SteeringWheel { rest: tf.rotation, angle: 0.0 });
        }
        for (mut t, parent) in &mut toggles {
            if parent.parent() != shell.0 {
                continue;
            }
            let (a, b) = t.nodes.unwrap_or((Entity::PLACEHOLDER, Entity::PLACEHOLDER));
            if name.as_str() == t.def.closed {
                t.nodes = Some((e, b));
            } else if name.as_str() == t.def.open {
                t.nodes = Some((a, e));
            }
        }
    }
}

/// Тент выезжает и складывается, а не просто мигает.
fn move_toggles(time: Res<Time>, mut toggles: Query<&mut Toggle>, mut nodes: Query<(&mut Transform, &mut Visibility)>) {
    for mut t in &mut toggles {
        let goal = if t.open { 1.0 } else { 0.0 };
        t.t += (goal - t.t).clamp(-1.0, 1.0) * (1.0 - (-time.delta_secs() * 3.0).exp());
        if (goal - t.t).abs() < 0.01 {
            t.t = goal;
        }
        let Some((closed, open)) = t.nodes else { continue };
        if let Ok((_, mut vis)) = nodes.get_mut(closed) {
            vis.set_if_neq(if t.t < 0.06 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Ok((mut tf, mut vis)) = nodes.get_mut(open) {
            vis.set_if_neq(if t.t < 0.06 { Visibility::Hidden } else { Visibility::Inherited });
            tf.scale.z = t.t.max(0.05);
        }
    }
}

/// Материал `glow` ярче белого: огонь, лампы и экраны сияют через bloom.
fn brighten_glow(
    new: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    for (name, m) in &new {
        if name.0 == "glow"
            && let Some(mut m) = mats.get_mut(&m.0)
            && m.base_color == Color::WHITE
        {
            m.base_color = Color::linear_rgb(2.4, 2.4, 2.4);
        }
    }
}
