//! Claude на большой карте: второй персонаж рядом с человеком. Тело, ходьба и
//! места у него те же, что у всех ([`home_walk::Walker`]), здесь только то,
//! кто и как его ведёт.

pub mod grid;

use avian3d::prelude::TransformInterpolation;
use bevy::prelude::*;
use home_walk::figure::Figure;
use home_walk::player::MovesConfig;
use home_walk::{spawn_walker, Player};

/// Персонаж, которого ведёт Claude.
#[derive(Component)]
pub struct Companion;

const MODEL: &str = "people/claude.glb";
/// Где встаёт: на поляне у костра, в стороне от колеи: по ней выезжает автобус.
const START: (Vec3, f32) = (Vec3::new(-3.4, 0.1, 1.9), -110.0);

pub struct CompanionPlugin;

impl Plugin for CompanionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, arrive);
    }
}

fn arrive(mut commands: Commands, mut configs: ResMut<Assets<MovesConfig>>, player: Query<(), With<Player>>, me: Query<(), With<Companion>>) {
    if player.is_empty() || !me.is_empty() {
        return;
    }
    let e = spawn_walker(&mut commands, &mut configs, "claude", START.0);
    commands.entity(e).insert((
        Companion,
        Figure(MODEL.into()),
        TransformInterpolation,
        home_walk::Walker { yaw: START.1.to_radians(), ..default() },
    ));
}
