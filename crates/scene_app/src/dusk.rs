//! Мир из `assets/worlds` внутри ronreel: сцена называет его полем
//! `world: "dusk"`, время мира идёт вместе со временем ролика.

use bevy::prelude::*;
use dusk_world::{DuskWorldPlugin, WorldReady, WorldTime};

use crate::player::Player;

pub struct DuskPlugin {
    pub world: String,
}

impl Plugin for DuskPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(DuskWorldPlugin { root: format!("worlds/{}", self.world) })
            .insert_resource(WorldTime { t: 0.0, manual: true })
            .add_systems(PreUpdate, hold_until_ready)
            .add_systems(Update, follow_player.after(crate::player::tick));
    }
}

/// Ролик не начинается, пока карта не встала на место.
fn hold_until_ready(ready: Res<WorldReady>, mut player: ResMut<Player>) {
    if !ready.0 {
        player.time = 0.0;
    }
}

/// Трава, огонь и дым — по времени ролика: запись ровная, на паузе всё замирает.
fn follow_player(player: Res<Player>, mut time: ResMut<WorldTime>) {
    // в начале ролика дым уже поднялся
    time.t = player.time + 40.0;
}
