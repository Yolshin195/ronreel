//! Телефон на большой карте: кто в кадре, свет и цвет ролика, какие клавиши
//! свободны. Сам телефон ничего о карте не знает, здесь их и знакомят.

use avian3d::prelude::RigidBodyDisabled;
use bevy::prelude::*;
use companion::Lantern;
use dusk_walk::view::View;
use dusk_walk::WalkReady;
use home_walk::data::SeatKind;
use home_walk::home::Spot;
use home_walk::walk::Seated;
use home_walk::{Player, Walker};
use phone::{Camcorder, ClipCamera, Keys, Near, OnCamera, PhonePlugin, PhoneSet, Quiet, WorldReady};
use std::path::PathBuf;

use crate::walk::Def;

/// Человек за этим компьютером.
const HUMAN: &str = "player";
/// Где телефон стоит в начале: перед креслами у костра.
const SPOT: Vec3 = Vec3::new(0.33, 0.0, 4.26);

pub struct WalkPhonePlugin(pub phone::Options);

impl Plugin for WalkPhonePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhonePlugin(self.0.clone()))
            .add_systems(Update, (tell, look_like_window, introduce, seat_claude).before(PhoneSet))
            .add_systems(Update, face_lens.after(PhoneSet));
    }
}

/// Настройки телефона из командной строки. Голос Claude выбирается один раз.
pub fn options(assets: &str, voice: Option<String>, mic: Option<String>, speakers: bool, width: u32, lines: Option<String>) -> phone::Options {
    match phone::voice::Engine::pick(voice.as_deref()) {
        Ok(engine) => {
            println!("Голос Claude: {}", engine.title());
            // скрипты озвучивают реплики голосом остальных сцен: он тот же
            if let Ok(engine) = crate::camcorder::voice::Engine::pick(voice.as_deref()) {
                crate::camcorder::voice::configure(crate::camcorder::voice::Settings { engine, human: "aleksey".into() });
            }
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
        steps: std::env::var("SCENE_CLOCK").is_ok_and(|c| c == "steps") || std::env::var("SCENE_VIDEO").is_ok(),
        font: "fonts/DejaVuSans.ttf".into(),
        spot: SPOT,
        script: lines.map(PathBuf::from),
    }
}

/// Мир готов; какие клавиши телефона свободны.
fn tell(
    ready: Res<WalkReady>,
    seated: Res<Seated>,
    view: Res<View>,
    mut world: ResMut<WorldReady>,
    mut keys: ResMut<Keys>,
    mut quiet: ResMut<Quiet>,
    (cam, player, mut near): (Option<Res<Camcorder>>, Query<&Transform, With<Player>>, ResMut<Near>),
) {
    world.0 = ready.0;
    quiet.0 = view.quiet || view.photo == 1.0;
    let drives = seated.0.as_ref().is_some_and(|s| s.0.kind == SeatKind::Drive);
    // на кадре заставки телефона не видно, а с дороги его кадр не нужен
    near.0 = !view.blind && view.photo < 1.0 && cam.zip(player.single().ok()).is_some_and(|(c, p)| c.place().distance(p.translation) < if drives { 1.5 } else { 12.0 });
    keys.set_if_neq(if drives || view.fly { Keys::Few } else { Keys::All });
}

/// Ролик того же цвета, что окно.
fn look_like_window(mut commands: Commands, def: Res<Def>, new: Query<Entity, Added<ClipCamera>>) {
    for e in &new {
        crate::look::apply_to_camera(&mut commands, e, &def.0.look, def.0.background);
    }
}

/// Человек и Claude — в кадре. Путник стоит на камне сам по себе: наводиться на
/// «обоих» вместе с ним незачем.
fn introduce(mut commands: Commands, new: Query<(Entity, &Name, Has<Player>), (Added<Walker>, Or<(With<Player>, With<Lantern>)>)>) {
    for (e, name, human) in &new {
        commands.entity(e).insert(OnCamera { name: name.to_string(), human });
    }
}

/// Пока Claude говорит на записи, он смотрит в объектив, а потом снова на человека.
fn face_lens(cam: Option<Res<Camcorder>>, mut all: Query<(&OnCamera, &mut companion::mind::Mind)>) {
    let Some(cam) = cam else { return };
    let Some(name) = cam.on_air() else { return };
    for (_, mut m) in all.iter_mut().filter(|(who, _)| who.name == name) {
        m.look(cam.place(), 0.4);
    }
}

/// С готовыми репликами (`--lines`) Claude ждёт в правом кресле.
fn seat_claude(
    mut commands: Commands,
    options: Res<phone::Options>,
    ready: Res<WalkReady>,
    seats: Query<(&Spot, &ChildOf)>,
    mut claude: Query<(Entity, &mut Walker), With<Lantern>>,
    mut done: Local<bool>,
) {
    if *done || options.script.is_none() || !ready.0 {
        return;
    }
    let chair = seats.iter().find_map(|(s, p)| match s {
        Spot::Seat(s) if s.key == "chair_right" => Some((s.clone(), p.parent())),
        _ => None,
    });
    let (Some(chair), Ok((e, mut w))) = (chair, claude.single_mut()) else { return };
    *done = true;
    w.yaw = chair.0.yaw.to_radians();
    w.seat = Some(chair);
    commands.entity(e).insert(RigidBodyDisabled);
}
