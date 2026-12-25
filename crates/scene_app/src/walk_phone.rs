//! Телефон на большой карте: кто в кадре, свет и цвет ролика, какие клавиши
//! свободны. Сам телефон ничего о карте не знает, здесь их и знакомят.

use bevy::prelude::*;
use companion::mind::{Line, Mind, Order};
use companion::{Lantern, Resident};
use dusk_walk::view::View;
use dusk_walk::WalkReady;
use home_walk::data::SeatKind;
use home_walk::walk::Seated;
use home_walk::{Player, Walker};
use phone::{ClipCamera, Keys, OnCamera, PhonePlugin, PhoneSet, Quiet, Spoke, WorldReady};
use std::path::PathBuf;

use crate::valley::Orders;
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
            .add_systems(Update, show_lines.after(PhoneSet));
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

/// Мир готов; какие клавиши телефона свободны.
fn tell(
    ready: Res<WalkReady>,
    seated: Res<Seated>,
    view: Res<View>,
    mut world: ResMut<WorldReady>,
    mut keys: ResMut<Keys>,
    mut quiet: ResMut<Quiet>,
) {
    world.0 = ready.0;
    quiet.0 = view.quiet || view.photo == 1.0;
    let drives = seated.0.as_ref().is_some_and(|s| s.0.kind == SeatKind::Drive);
    keys.set_if_neq(if drives || view.fly { Keys::Few } else { Keys::All });
}

/// Ролик того же цвета, что окно.
fn look_like_window(mut commands: Commands, def: Res<Def>, new: Query<Entity, Added<ClipCamera>>) {
    for e in &new {
        crate::look::apply_to_camera(&mut commands, e, &def.0.look, def.0.background);
    }
}

/// Все персонажи карты известны телефону; «оба» — это человек и Claude.
#[allow(clippy::type_complexity)]
fn introduce(mut commands: Commands, new: Query<(Entity, &Name, Has<Player>, Option<&Resident>, Has<Lantern>), (With<Walker>, Without<OnCamera>)>) {
    for (e, name, human, who, claude) in &new {
        let title = who.map_or("человек", |r| r.title);
        commands.entity(e).insert(OnCamera { name: name.to_string(), title: title.into(), human, lead: human || claude });
    }
}

/// Реплика началась: подпись над головой и свет фонаря.
fn show_lines(mut spoke: MessageReader<Spoke>, mut minds: Query<(&OnCamera, &mut Mind)>) {
    for s in spoke.read() {
        for (_, mut m) in minds.iter_mut().filter(|(who, _)| who.name == s.actor) {
            m.line = Some(Line::new(s.text.clone(), s.seconds, s.levels.clone()));
            if let Some(lens) = s.lens {
                m.look(lens, s.seconds);
            }
        }
    }
}

/// С готовыми репликами (`--lines`) Claude сам идёт в правое кресло.
fn seat_claude(options: Res<phone::Options>, ready: Res<WalkReady>, orders: Res<Orders>, mut done: Local<bool>) {
    if !*done && options.script.is_some() && ready.0 {
        *done = true;
        orders.give(Order::Sit { seat: "chair_right".into() });
    }
}
