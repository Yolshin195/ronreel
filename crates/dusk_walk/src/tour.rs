//! Проверка без человека: `WALK_TOUR="x,z;x,z;…"` — герой сам идёт по точкам
//! и пишет в журнал, дошёл ли, `@место` — прыжок, `!имя` — кадр в `WALK_OUT`,
//! `#r` — нажать клавишу, `+5` — подождать столько секунд.

use avian3d::prelude::Collisions;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use home_walk::{Player, PlayerInput};

use crate::hud::Speed;
use crate::view::View;
use crate::{GoTo, Walk, WalkReady};

#[derive(Debug, Clone, PartialEq)]
pub enum Leg {
    To(Vec2),
    Jump(String),
    Shot(String),
    /// Посмотреть: поворот и наклон, градусы.
    Look(f32, f32),
    /// Нажать клавишу-букву.
    Key(char),
    Wait(f32),
}

pub fn parse(s: &str) -> Vec<Leg> {
    s.split(';')
        .filter_map(|p| {
            let p = p.trim();
            if let Some(k) = p.strip_prefix('@') {
                return Some(Leg::Jump(k.into()));
            }
            if let Some(k) = p.strip_prefix('!') {
                return Some(Leg::Shot(k.into()));
            }
            if let Some(k) = p.strip_prefix('#') {
                return k.chars().next().map(Leg::Key);
            }
            if let Some(k) = p.strip_prefix('+') {
                return k.parse().ok().map(Leg::Wait);
            }
            let look = p.strip_prefix('^');
            let (a, b) = look.unwrap_or(p).split_once(',')?;
            let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            Some(if look.is_some() { Leg::Look(a, b) } else { Leg::To(Vec2::new(a, b)) })
        })
        .collect()
}

#[derive(Resource)]
struct Tour {
    legs: Vec<Leg>,
    out: String,
    next: usize,
    wait: u32,
    time: f32,
    best: f32,
    failed: u32,
    /// Худший и средний кадр, мс.
    frames: (f32, f32, u32),
}

pub struct TourPlugin;

impl Plugin for TourPlugin {
    fn build(&self, app: &mut App) {
        let Ok(s) = std::env::var("WALK_TOUR") else { return };
        app.insert_resource(Tour {
            legs: parse(&s),
            out: std::env::var("WALK_OUT").unwrap_or_else(|_| ".".into()),
            next: 0,
            wait: 0,
            time: 0.0,
            best: f32::MAX,
            failed: 0,
            frames: (0.0, 0.0, 0),
        })
        .init_resource::<Finger>()
        .add_systems(PreUpdate, press.after(bevy::input::InputSystems))
        .add_systems(PostUpdate, tour);
    }
}

/// Клавиша, которую тур нажмёт в начале следующего кадра.
#[derive(Resource, Default)]
struct Finger(Option<KeyCode>);

fn press(mut f: ResMut<Finger>, mut keys: ResMut<ButtonInput<KeyCode>>, mut down: Local<Option<KeyCode>>) {
    if let Some(k) = down.take() {
        keys.release(k);
    }
    if let Some(k) = f.0.take() {
        keys.press(k);
        *down = Some(k);
    }
}

fn key(c: char) -> Option<KeyCode> {
    use KeyCode::*;
    let all = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU,
        KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    all.get((c.to_ascii_lowercase() as usize).checked_sub('a' as usize)?).copied()
}

#[allow(clippy::too_many_arguments)]
fn tour(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut t: ResMut<Tour>,
    ready: Res<WalkReady>,
    walk: Option<Res<Walk>>,
    speed: Res<Speed>,
    mut view: ResMut<View>,
    mut input: ResMut<PlayerInput>,
    player: Query<&Transform, With<Player>>,
    mut go: MessageWriter<GoTo>,
    mut exit: MessageWriter<AppExit>,
    mut cam: Query<&mut Camera, With<crate::view::WalkCamera>>,
    (hits, mut finger, who, names): (Collisions, ResMut<Finger>, Query<Entity, With<Player>>, Query<(Option<&Name>, Option<&ChildOf>, &GlobalTransform)>),
) {
    let Ok(mut cam) = cam.single_mut() else { return };
    // между кадрами не рисуем: проверка идёт быстро и без видеокарты
    if std::env::var("WALK_BLIND").is_ok() {
        cam.is_active = false;
    }
    let (true, Some(walk), Ok(p)) = (ready.0, walk, player.single()) else { return };
    let Some(leg) = t.legs.get(t.next).cloned() else {
        t.wait += 1;
        if t.wait == 10 {
            let (worst, sum, n) = t.frames;
            println!("итог: не дошёл {} раз, кадр в среднем {:.0} мс, худший {:.0} мс, физика {:.2} мс", t.failed, sum / n.max(1) as f32, worst, speed.physics);
            exit.write(if t.failed == 0 { AppExit::Success } else { AppExit::error() });
        }
        return;
    };
    let ms = real.delta_secs() * 1000.0;
    t.frames = (t.frames.0.max(ms), t.frames.1 + ms, t.frames.2 + 1);
    let done = match &leg {
        Leg::Jump(k) => {
            view.leaving = true;
            view.photo = 0.0;
            if let Some(n) = walk.0.starts.iter().position(|s| s.0 == *k) {
                go.write(GoTo(n));
            }
            true
        }
        Leg::Look(yaw, pitch) => {
            input.yaw = yaw.to_radians();
            input.pitch = pitch.to_radians();
            t.wait += 1;
            t.wait > 20
        }
        Leg::Key(c) => {
            finger.0 = key(*c);
            true
        }
        Leg::Wait(s) => {
            t.time += time.delta_secs();
            t.time > *s
        }
        Leg::Shot(name) => {
            cam.is_active = true;
            t.wait += 1;
            if t.wait == 12 {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}/{name}.png", t.out)));
            }
            t.wait > 16
        }
        Leg::To(goal) => {
            view.leaving = true;
            view.photo = 0.0;
            let d = *goal - Vec2::new(p.translation.x, p.translation.z);
            t.time += time.delta_secs();
            if d.length() < t.best - 0.3 {
                t.best = d.length();
                t.time = 0.0;
            }
            input.yaw = (-d.x).atan2(-d.y);
            input.walk = Vec2::Y;
            input.run = d.length() > 4.0;
            let there = d.length() < 0.45;
            if !there && t.time > 3.0 {
                t.failed += 1;
                // обо что упёрлись: имена от детали к корню
                let about: Vec<String> = who.single().into_iter().flat_map(|e| hits.collisions_with(e).filter(|c| c.is_touching()).map(move |c| if c.collider1 == e { c.collider2 } else { c.collider1 }).collect::<Vec<_>>())
                    .map(|mut e| {
                        let mut line = names.get(e).map(|n| format!("{:.2}", n.2.translation())).unwrap_or_default();
                        while let Ok((n, up, _)) = names.get(e) {
                            line += &format!(" ‹{}", n.map(|n| n.as_str()).unwrap_or("·"));
                            let Some(up) = up else { break };
                            e = up.parent();
                        }
                        line
                    })
                    .collect();
                println!("застрял по пути к {goal}: ноги {:.2}, упёрся: {}", p.translation - Vec3::Y * home_walk::player::FLOAT, about.join("; "));
            } else if there {
                println!("дошёл до {goal}, высота ног {:.2}", p.translation.y - home_walk::player::FLOAT);
            }
            there || t.time > 3.0
        }
    };
    if done {
        t.next += 1;
        t.wait = 0;
        t.time = 0.0;
        t.best = f32::MAX;
        if matches!(leg, Leg::To(_)) {
            input.walk = Vec2::ZERO;
            input.run = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tour_is_read_in_order() {
        let t = parse("@town; 1,-2 ;^90,-5;!вид;#r;+2.5");
        assert_eq!(t, vec![Leg::Jump("town".into()), Leg::To(Vec2::new(1.0, -2.0)), Leg::Look(90.0, -5.0), Leg::Shot("вид".into()), Leg::Key('r'), Leg::Wait(2.5)]);
    }
}
