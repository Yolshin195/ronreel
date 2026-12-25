//! Телефон на большой карте: кто в кадре, свет и цвет ролика, рука героя.
//! Сам телефон ничего о карте не знает, здесь их и знакомят.

use bevy::prelude::*;
use dusk_walk::view::{walk_body, Body, Limb, View};
use dusk_walk::WalkReady;
use home_walk::data::SeatKind;
use home_walk::walk::Seated;
use phone::{Camcorder, ClipCamera, HoldsPhone, Keys, OnCamera, PhonePlugin, PhoneSet, WorldReady};
use std::path::PathBuf;

use crate::walk::Def;

/// Человек за этим компьютером.
const HUMAN: &str = "aleksey";
/// Где телефон стоит в начале: перед креслами у костра.
const SPOT: Vec3 = Vec3::new(0.15, 0.0, 4.35);

pub struct WalkPhonePlugin(pub phone::Options);

impl Plugin for WalkPhonePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhonePlugin(self.0.clone()))
            .add_systems(Update, (tell, look_like_window).before(PhoneSet))
            .add_systems(Update, (mark_hero, hold).after(walk_body));
    }
}

/// Настройки телефона из командной строки. Голос Claude выбирается один раз.
pub fn options(assets: &str, voice: Option<String>, mic: Option<String>, speakers: bool, width: u32, lines: Option<String>) -> phone::Options {
    match phone::voice::Engine::pick(voice.as_deref()) {
        Ok(engine) => {
            println!("Голос Claude: {}", engine.title());
            phone::voice::configure(phone::voice::Settings { engine, human: HUMAN.into() });
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
    // рядом с assets: ronreel/out
    let root = std::path::Path::new(assets).canonicalize().unwrap_or_else(|_| assets.into());
    let out = root.parent().unwrap_or(&root).join("out");
    phone::Options {
        out: out.join("clips"),
        photos: out.join("photos"),
        mic: mic.unwrap_or_default(),
        speakers,
        width,
        steps: std::env::var("SCENE_CLOCK").is_ok_and(|c| c == "steps"),
        font: "fonts/DejaVuSans.ttf".into(),
        spot: SPOT,
        script: lines.map(PathBuf::from),
    }
}

/// Мир готов; какие клавиши телефона свободны; куда повёрнут герой.
fn tell(
    ready: Res<WalkReady>,
    seated: Res<Seated>,
    cam: Option<Res<Camcorder>>,
    mut view: ResMut<View>,
    mut world: ResMut<WorldReady>,
    mut keys: ResMut<Keys>,
) {
    world.0 = ready.0;
    let drives = seated.0.as_ref().is_some_and(|s| s.0.kind == SeatKind::Drive);
    keys.set_if_neq(if drives || view.fly { Keys::Few } else { Keys::All });
    let face = cam.is_some_and(|c| c.human_films());
    if view.face != face {
        view.face = face;
    }
}

/// Ролик того же цвета, что окно.
fn look_like_window(mut commands: Commands, def: Res<Def>, new: Query<Entity, Added<ClipCamera>>) {
    for e in &new {
        crate::look::apply_to_camera(&mut commands, e, &def.0.look, def.0.background);
    }
}

fn mark_hero(mut commands: Commands, new: Query<Entity, Added<Body>>) {
    for e in &new {
        commands.entity(e).insert(OnCamera { name: HUMAN.into(), human: true, head: Vec3::new(0.0, 1.73, 0.0) });
    }
}

/// Рука с телефоном: поверх шага и посадки.
fn hold(hands: Query<(&HoldsPhone, &Children)>, mut limbs: Query<(&Limb, &mut Transform)>) {
    for (h, children) in hands.iter().filter(|h| h.0.up > 0.0) {
        for c in children.iter() {
            let Ok((l, mut t)) = limbs.get_mut(c) else { continue };
            // правая рука: её шаг с левой ноги, поэтому сторона −1
            if l.arm && l.side < 0.0 {
                let reach = if h.front { 1.85 } else { 1.45 };
                t.rotation = t.rotation.slerp(Quat::from_rotation_x(reach), h.up);
            }
        }
    }
}
