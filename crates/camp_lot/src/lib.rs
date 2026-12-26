//! Стоянка домов на колёсах: участок с двумя заездами, четыре дома с
//! открытыми дверями и тентами, общий костёр. Один кусок любой карты.
//! Машины с рисованным видом (паровая повозка) — см. [`paint`]; она стоит в
//! дальней деревне, крейт `village`.
//!
//! ```ignore
//! app.add_plugins(CampLotPlugin { at: Transform::from_xyz(25.0, -43.77, -196.0) });
//! ```
//!
//! Земля участка — Y = 0 в его координатах, середина — начало координат,
//! подъезд с +X. Что где стоит — `assets/homes/camp_lot.ron`.
//! Нужны `HomePhysicsPlugin`, `PlayerPlugin` и `WalkPlugin` из `home_walk`;
//! солнце, небо и герой — забота карты.

pub mod paint;
pub mod vehicle;

use bevy::prelude::*;
use home_walk::data::*;
use home_walk::home::{HomeCorePlugin, Loading, RonText, Spawner};

use vehicle::{RangePlugin, ShowRange, VehicleDef, VehiclePlugin};

/// Имя корня стоянки в мире.
pub const ROOT: &str = "camp_lot";

pub struct CampLotPlugin {
    /// Середина участка. Y — уровень земли.
    pub at: Transform,
}

/// Папка с файлами домов внутри assets.
const DIR: &str = "homes";

#[derive(Resource)]
struct Lot {
    at: Transform,
    place: Handle<RonText>,
    items: Handle<RonText>,
    homes: Vec<(Handle<RonText>, Handle<RonText>)>,
}

/// Стоянка уже в мире (модели ещё могут догружаться).
#[derive(Resource)]
pub struct LotSpawned;

impl Plugin for CampLotPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<HomeCorePlugin>() {
            app.add_plugins(HomeCorePlugin);
        }
        // пока стоянки нет, мир считается незагруженным
        app.world_mut().resource_mut::<Loading>().total += 1;
        let at = self.at;
        app.add_plugins((VehiclePlugin, RangePlugin, paint::PaintPlugin))
            .add_systems(Startup, move |mut commands: Commands, s: Res<AssetServer>| {
                commands.insert_resource(Lot {
                    at,
                    place: s.load(format!("{DIR}/{ROOT}.ron")),
                    items: s.load(format!("{DIR}/items.ron")),
                    homes: vec![],
                });
            })
            .add_systems(Update, spawn.run_if(resource_exists::<Lot>.and_then(not(resource_exists::<LotSpawned>))));
    }
}

fn read<T: serde::de::DeserializeOwned>(what: &str, text: &str) -> T {
    parse(what, text).unwrap_or_else(|e| panic!("{e}"))
}

fn spawn(mut commands: Commands, server: Res<AssetServer>, texts: Res<Assets<RonText>>, mut lot: ResMut<Lot>, mut loading: ResMut<Loading>) {
    let (Some(place), Some(items)) = (texts.get(&lot.place), texts.get(&lot.items)) else { return };
    let place: CampDef = read(ROOT, &place.0);
    if lot.homes.is_empty() {
        lot.homes = place
            .homes
            .iter()
            .map(|h| (server.load(format!("{DIR}/{}.ron", h.home)), server.load(format!("{DIR}/vehicles/{}.ron", h.home))))
            .collect();
        return;
    }
    let defs: Vec<(HomeDef, VehicleDef)> = lot
        .homes
        .iter()
        .zip(&place.homes)
        .filter_map(|((h, c), at)| Some((read(&at.home, &texts.get(h)?.0), read(&at.home, &texts.get(c)?.0))))
        .collect();
    if defs.len() < place.homes.len() {
        return;
    }
    let lib: ItemLib = read("items.ron", &items.0);
    let mut s = Spawner { server: &server, dir: DIR, lib: &lib, count: 0 };
    let (homes, cars): (Vec<_>, Vec<_>) = defs.into_iter().unzip();
    let (_, bodies) = s.place(&mut commands, ROOT, &place, homes, lot.at);
    for ((body, car), h) in bodies.into_iter().zip(cars).zip(&place.homes) {
        let tf = lot.at * Transform::from_xyz(h.at.0, h.at.1, h.at.2).with_rotation(Quat::from_rotation_y(h.yaw.to_radians()));
        let far = s.model(&mut commands, body, &format!("shells/{}", car.lod), Transform::default());
        commands.entity(far).insert(ShowRange(vehicle::FAR, f32::MAX));
        vehicle::equip(&mut commands, &mut s, body, tf, car);
    }
    loading.total += s.count;
    loading.total -= 1;
    commands.insert_resource(LotSpawned);
}
