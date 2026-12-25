//! Путник с заставки: житель без человека за спиной. Стоит на своём камне, как
//! на первом кадре: дышит, оглядывает долину, поворачивает голову к тому, кто подошёл.

use std::f32::consts::TAU;

use bevy::prelude::*;
use dusk_world::Piece;

use crate::mind::Me;
use crate::words::Scene;

/// Камень над долиной: где ноги и куда смотрит.
pub const STONE: (Vec3, f32) = (Vec3::new(2.42, 0.606, -0.62), -6.0);
/// Ближе этого, в метрах, человек уже рядом: путник поворачивает к нему голову.
const NEAR: f32 = 4.5;
/// Насколько поворачивает: дальше за взглядом пошло бы и тело.
const NECK: f32 = 0.8;

/// Стоит и смотрит вокруг.
#[derive(Component)]
pub struct Watcher;

/// Живой путник вместо неподвижной фигуры карты.
pub fn replace_statue(mut commands: Commands, still: Query<(Entity, &Piece), Added<Piece>>) {
    for (e, p) in &still {
        if p.0 == "traveller" {
            commands.entity(e).despawn();
        }
    }
}

/// Неторопливый взгляд по долине: насколько в сторону и насколько вниз, в радианах.
fn glance(t: f32) -> (f32, f32) {
    let wave = |period: f32| (t * TAU / period).sin();
    (0.35 * wave(23.0) + 0.2 * wave(61.0), -0.05 + 0.05 * wave(17.0))
}

pub fn live(time: Res<Time>, scene: Scene, mut all: Query<Me, With<Watcher>>) {
    let k = 1.0 - (-time.delta_secs() * 1.5).exp();
    let turn = |a: f32| a - TAU * (a / TAU).round();
    for mut me in &mut all {
        me.act.shade = true;
        let at = me.tf.translation;
        let guest = scene.people().iter().find(|p| p.human && p.at.distance(at) < NEAR);
        let (yaw, pitch) = match guest.map(|p| p.at - at) {
            Some(d) => (turn((-d.x).atan2(-d.z) - STONE.1.to_radians()).clamp(-NECK, NECK), -0.1),
            None => glance(time.elapsed_secs()),
        };
        me.w.yaw += turn(STONE.1.to_radians() + yaw - me.w.yaw) * k;
        me.w.pitch += (pitch - me.w.pitch) * k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glance_stays_on_the_valley() {
        for i in 0..2000 {
            let (yaw, pitch) = glance(i as f32 * 0.3);
            assert!(yaw.abs() < 0.6 && pitch.abs() < 0.15);
        }
    }
}
