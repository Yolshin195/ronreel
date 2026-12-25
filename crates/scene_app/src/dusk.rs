//! Мир из `assets/worlds` внутри ronreel: сцена называет его полем
//! `world: "dusk"`, время мира идёт вместе со временем ролика.

use bevy::prelude::*;
use dusk_walk::homes::MapHomesPlugin;
use dusk_world::{DuskWorldPlugin, WorldReady, WorldTime};
use home_walk::home::Loading;
use home_walk::physics::Door;
use home_walk::{CampSource, HomePlugin};

use crate::player::Player;

pub struct DuskPlugin {
    pub world: String,
}

impl Plugin for DuskPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            DuskWorldPlugin { root: format!("worlds/{}", self.world) },
            // дома и вещи те же, что в прогулке, но без физики: в ролике всё стоит
            HomePlugin(CampSource { dir: "homes".into(), camp: "map".into() }),
            MapHomesPlugin,
        ))
            .insert_resource(WorldTime { t: 0.0, manual: true })
            .add_systems(PreUpdate, hold_until_ready)
            .add_systems(PostUpdate, open_doors.before(TransformSystems::Propagate))
            .add_systems(Update, follow_player.after(crate::player::tick));
    }
}

/// Ролик не начинается, пока карта не встала на место.
fn hold_until_ready(ready: Res<WorldReady>, homes: Res<Loading>, mut player: ResMut<Player>) {
    if !ready.0 || !homes.done() {
        player.time = 0.0;
    }
}

/// Трава, огонь и дым — по времени ролика: запись ровная, на паузе всё замирает.
fn follow_player(player: Res<Player>, mut time: ResMut<WorldTime>) {
    // в начале ролика дым уже поднялся
    time.t = player.time + 40.0;
}

/// Петли без физики не крутятся: открытую дверь ставим на место сами.
fn open_doors(mut doors: Query<(&Door, &mut Transform), Changed<Door>>) {
    for (d, mut t) in &mut doors {
        if d.open {
            t.rotation *= Quat::from_rotation_y(d.open_angle);
        }
    }
}
