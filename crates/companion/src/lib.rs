//! Те, кто живёт на большой карте кроме человека: Claude, которого ведёт он сам
//! через MCP, и путник с заставки, который стоит на своём камне.
//!
//! Тело, ходьба и места у всех одни и те же, что у человека
//! ([`home_walk::Walker`]). Кто персонажем управляет — отдельно: просьбы
//! ([`mind::Order`]) Claude приходят из MCP ([`mind::hear`]), а путник
//! просто смотрит вокруг ([`npc`]).

pub mod bubble;
pub mod grid;
pub mod mind;
pub mod npc;
pub mod survey;
pub mod words;

use avian3d::prelude::{LockedAxes, TransformInterpolation};
use bevy::prelude::*;
use home_walk::figure::Figure;
use home_walk::player::MovesConfig;
use home_walk::{spawn_walker, Player};

/// Житель карты: персонаж, которого ведёт не человек у окна.
#[derive(Component, Clone, Copy, Debug)]
pub struct Resident {
    /// Имя для просьб и как его зовут.
    pub name: &'static str,
    pub title: &'static str,
}

/// Персонаж Claude: просьбы из MCP — ему.
#[derive(Component)]
pub struct Lantern;

/// Claude встаёт на поляне у костра, в стороне от колеи: по ней выезжает автобус.
const CLAUDE: (Vec3, f32) = (Vec3::new(-3.4, 0.1, 1.9), -110.0);

pub struct CompanionPlugin;

impl Plugin for CompanionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<dusk_walk::GoTo>()
            .init_resource::<words::Roster>()
            .add_systems(Update, (arrive, npc::replace_statue, survey::draw, (words::count_people, mind::hear, npc::live, mind::think, mind::keep_up, mind::talk).chain()))
            .add_systems(PostUpdate, bubble::show.after(TransformSystems::Propagate));
    }
}

fn arrive(mut commands: Commands, mut configs: ResMut<Assets<MovesConfig>>, player: Query<(), With<Player>>, here: Query<(), With<Resident>>) {
    if player.is_empty() || !here.is_empty() {
        return;
    }
    let mut settle = |name, title, model: &str, at: Vec3, yaw: f32| {
        let e = spawn_walker(&mut commands, &mut configs, name, at);
        commands
            .entity(e)
            .insert((Resident { name, title }, mind::Mind::default(), Figure(model.into()), TransformInterpolation, home_walk::Walker { yaw: yaw.to_radians(), ..default() }))
            .id()
    };
    let claude = settle("claude", "Claude", "people/claude.glb", CLAUDE.0, CLAUDE.1);
    let traveller = settle("traveller", "Путник", "people/traveller.glb", npc::STONE.0, npc::STONE.1);
    commands.entity(claude).insert(Lantern);
    commands.entity(traveller).insert((npc::Watcher, LockedAxes::ALL_LOCKED));
}
