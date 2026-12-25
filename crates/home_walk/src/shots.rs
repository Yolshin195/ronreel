//! Кадры без участия человека: `WALK_SHOTS="имя:x,y,z,tx,ty,tz;…"`,
//! `WALK_OUT=папка`. Вместо координат можно место: `имя@дом/ключ`.

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use crate::home::*;
use crate::physics::Door;
use crate::walk::Eyes;

#[derive(Resource)]
pub struct Shots {
    list: Vec<(String, String)>,
    out: String,
    next: usize,
    wait: usize,
}

impl Shots {
    pub fn from_env() -> Option<Self> {
        let list = std::env::var("WALK_SHOTS").ok()?;
        let list = list
            .split(';')
            .filter_map(|s| s.split_once([':', '@']).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())))
            .collect();
        Some(Self { list, out: std::env::var("WALK_OUT").unwrap_or_else(|_| ".".into()), next: 0, wait: 0 })
    }
}

pub fn take(
    mut commands: Commands,
    shots: Option<ResMut<Shots>>,
    loading: Res<Loading>,
    homes: Query<(&Home, &GlobalTransform)>,
    mut doors: Query<&mut Door>,
    mut eyes: Query<&mut Transform, With<Eyes>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut s) = shots else { return };
    if !loading.done() {
        return;
    }
    let Ok(mut e) = eyes.single_mut() else { return };
    if s.next >= s.list.len() {
        s.wait += 1;
        if s.wait > 12 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let (name, at) = s.list[s.next].clone();
    if s.next == 0 && s.wait == 0 {
        for mut d in &mut doors {
            d.open = std::env::var("WALK_DOORS").is_ok();
        }
    }
    let n: Vec<f32> = at.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if n.len() == 6 {
        *e = Transform::from_xyz(n[0], n[1], n[2]).looking_at(Vec3::new(n[3], n[4], n[5]), Vec3::Y);
    } else if let Some((home, key)) = at.split_once('/') {
        for (h, gt) in &homes {
            if h.0.name != home {
                continue;
            }
            if let Some(seat) = h.0.seats.iter().find(|q| q.key == key) {
                let r = Quat::from_euler(EulerRot::YXZ, seat.yaw.to_radians(), seat.pitch.to_radians(), 0.0);
                *e = Transform::from_translation(gt.transform_point(v(seat.eye))).with_rotation(gt.rotation() * r);
            }
            // или вид в координатах дома: «имя@дом/x,y,z,tx,ty,tz»
            let n: Vec<f32> = key.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() == 6 {
                *e = Transform::from_translation(gt.transform_point(Vec3::new(n[0], n[1], n[2])))
                    .looking_at(gt.transform_point(Vec3::new(n[3], n[4], n[5])), Vec3::Y);
            }
        }
    }
    s.wait += 1;
    let need = if s.next == 0 { 45 } else { 6 };
    if s.wait == need {
        let path = format!("{}/{name}.png", s.out);
        info!("кадр {path}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    } else if s.wait > need + 2 {
        s.wait = 0;
        s.next += 1;
    }
}
