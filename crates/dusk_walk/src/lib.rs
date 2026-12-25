//! Большая карта пешком: мир [`dusk_world`] плюс ходьба, двери и дома на
//! колёсах из [`home_walk`]. Здесь то, чего нет ни там, ни там: твёрдые земля
//! и постройки ([`solid`]), камера ([`view`]), строка состояния ([`hud`]) и
//! мелочи стоящих на карте домов ([`homes`]).

pub mod drive;
pub mod homes;
pub mod hud;
pub mod solid;
pub mod tour;
pub mod view;

use avian3d::prelude::*;
use bevy::prelude::*;
use dusk_world::WorldReady;
use home_walk::home::Loading;
use home_walk::player::FLOAT;
use home_walk::figure::FigurePlugin;
use home_walk::{Player, Walker};
use serde::Deserialize;

/// `assets/worlds/<мир>/walk.ron`, пишет `tools/world/build.py`.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
#[serde(rename = "Walk")]
pub struct WalkDef {
    /// Откуда начать: ключ, название, где ноги, куда смотрит (градусы).
    pub starts: Vec<(String, String, Vec3, f32)>,
    /// Край обрыва: ломаные, за которые герой не шагнёт.
    pub edges: Vec<Vec<Vec3>>,
    /// Границы карты: x от и до, z от и до.
    pub limits: (f32, f32, f32, f32),
    /// Уровень, ниже которого в воду не уйти.
    pub water: f32,
    /// Кадр заставки: где камера, поворот и наклон, вертикальный угол (градусы).
    pub photo: (Vec3, f32, f32, f32),
}

#[derive(Resource, Clone)]
pub struct Walk(pub WalkDef);

/// Всё загружено, под героем твёрдая земля.
#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub struct WalkReady(pub bool);

/// Перейти в место: номер в [`WalkDef::starts`].
#[derive(Message)]
pub struct GoTo(pub usize);

pub struct DuskWalkPlugin {
    /// Папка мира в assets.
    pub root: String,
    /// Ключ места, с которого начать.
    pub start: Option<String>,
}

#[derive(Resource)]
struct Source(Handle<WalkDef>, Option<String>);

impl Plugin for DuskWalkPlugin {
    fn build(&self, app: &mut App) {
        let (root, start) = (self.root.clone(), self.start.clone());
        app.init_asset::<WalkDef>()
            .register_asset_loader(dusk_world::def::RonLoader::<WalkDef>::new("walk.ron"))
            .init_resource::<WalkReady>()
            .add_message::<GoTo>()
            .add_systems(Startup, move |mut c: Commands, s: Res<AssetServer>| {
                c.insert_resource(Source(s.load(format!("{root}/dusk.walk.ron")), start.clone()));
            })
            .add_systems(Update, (wait_for_ground, read_def.run_if(not(resource_exists::<Walk>)), go_to, keep_on_map).chain())
            .add_plugins((FigurePlugin, homes::MapHomesPlugin, drive::DrivePlugin, solid::SolidPlugin, view::ViewPlugin, hud::StatePlugin, tour::TourPlugin));
    }
}

/// Персонаж появляется раньше твёрдой земли: пусть подождёт, а не падает.
fn wait_for_ground(mut commands: Commands, new: Query<Entity, Added<Walker>>) {
    for e in &new {
        commands.entity(e).insert((RigidBodyDisabled, Visibility::default()));
    }
}

fn read_def(mut c: Commands, src: Option<Res<Source>>, defs: Res<Assets<WalkDef>>, players: Query<(), With<Player>>, mut go: MessageWriter<GoTo>) {
    let Some(src) = src else { return };
    let Some(d) = defs.get(&src.0) else { return };
    if players.is_empty() {
        return;
    }
    let n = src.1.as_ref().and_then(|k| d.starts.iter().position(|s| s.0 == *k)).unwrap_or(0);
    if let Some(k) = src.1.as_ref().filter(|k| d.starts.iter().all(|s| s.0 != **k)) {
        let all: Vec<_> = d.starts.iter().map(|s| s.0.as_str()).collect();
        warn!("нет места «{k}», есть: {}", all.join(", "));
    }
    go.write(GoTo(n));
    c.insert_resource(Walk(d.clone()));
}

/// Поставить героя в место. Пока под ним нет земли, он висит неподвижно.
fn go_to(
    mut msgs: MessageReader<GoTo>,
    mut commands: Commands,
    walk: Option<Res<Walk>>,
    mut ready: ResMut<WalkReady>,
    mut input: ResMut<home_walk::PlayerInput>,
    mut player: Query<(Entity, &mut Transform, &mut Position, &mut LinearVelocity), With<Player>>,
    mut wait: Local<Option<usize>>,
) {
    if let Some(m) = msgs.read().last() {
        *wait = Some(m.0);
    }
    let (Some(n), Some(walk)) = (*wait, walk) else { return };
    let (Ok((e, mut t, mut p, mut v)), Some(s)) = (player.single_mut(), walk.0.starts.get(n)) else { return };
    *wait = None;
    if input.seated {
        return;
    }
    t.translation = s.2 + Vec3::Y * (FLOAT + 0.05);
    p.0 = t.translation;
    v.0 = Vec3::ZERO;
    input.yaw = s.3.to_radians();
    input.pitch = -0.08;
    ready.0 = false;
    commands.entity(e).insert(RigidBodyDisabled);
}

/// Провалился или улетел — вернуть на ближайшее место.
fn keep_on_map(walk: Option<Res<Walk>>, player: Query<&Transform, With<Player>>, mut go: MessageWriter<GoTo>) {
    let (Some(w), Ok(t)) = (walk, player.single()) else { return };
    if t.translation.y < w.0.water - 25.0 {
        let near = |s: &(String, String, Vec3, f32)| (s.2 - t.translation).with_y(0.0).length();
        let n = (0..w.0.starts.len()).min_by(|a, b| near(&w.0.starts[*a]).total_cmp(&near(&w.0.starts[*b])));
        go.write(GoTo(n.unwrap_or(0)));
    }
}

/// Мир и дома на месте.
pub fn loaded(world: Res<WorldReady>, homes: Res<Loading>) -> bool {
    world.0 && homes.done()
}
