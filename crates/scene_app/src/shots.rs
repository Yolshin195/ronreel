//! Кадры в PNG без участия человека — заготовка под запись видео.
//!
//! `SCENE_SHOTS=2,6,10.5 SCENE_SHOTS_DIR=shots cargo run --release`
//! сохранит кадры на 2, 6 и 10.5 секунде и закроет окно.

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use std::path::PathBuf;

use crate::player::Player;

#[derive(Resource)]
pub struct Shots {
    times: Vec<f32>,
    dir: PathBuf,
    next: usize,
}

impl Shots {
    pub fn from_env() -> Option<Self> {
        let spec = std::env::var("SCENE_SHOTS").ok()?;
        let mut times: Vec<f32> = spec.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        times.sort_by(f32::total_cmp);
        let dir = PathBuf::from(std::env::var("SCENE_SHOTS_DIR").unwrap_or_else(|_| "shots".into()));
        std::fs::create_dir_all(&dir).ok()?;
        Some(Self { times, dir, next: 0 })
    }
}

pub fn take_shots(
    mut commands: Commands,
    player: Res<Player>,
    shots: Option<ResMut<Shots>>,
    world: Option<Res<dusk_world::WorldReady>>,
    mut exit: MessageWriter<AppExit>,
) {
    // мир ещё грузится — рано снимать
    if world.is_some_and(|w| !w.0) {
        return;
    }
    let Some(mut shots) = shots else { return };
    if let Some(&t) = shots.times.get(shots.next) {
        if player.time >= t {
            let path = shots.dir.join(format!("frame_{:06.2}.png", t));
            info!("кадр {}", path.display());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            shots.next += 1;
        }
    } else if player.time >= shots.times.last().copied().unwrap_or(0.0) + 1.0 {
        exit.write(AppExit::Success);
    }
}
