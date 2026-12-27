//! Строка состояния: кадры в секунду, сколько из них уходит на физику,
//! название места, подсказка про клавиши карты.

use bevy::prelude::*;
use home_drive::{Towed, Vehicle};
use home_walk::Player;

use crate::caravan::{Cruise, Notice};
use crate::drive::Driving;
use crate::view::View;
use crate::{Walk, WalkReady};

#[derive(Component)]
struct Line;

/// Шрифт с кириллицей.
#[derive(Resource, Clone)]
pub struct StateFont(pub String);

/// Сглаженные время кадра и время физики, мс.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct Speed {
    pub frame: f32,
    pub physics: f32,
    start: Option<bevy::platform::time::Instant>,
    sum: f32,
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Speed>()
            // физика и ходьба целиком живут в шагах FixedMain
            .add_systems(FixedFirst, |mut s: ResMut<Speed>| s.start = Some(bevy::platform::time::Instant::now()))
            .add_systems(FixedLast, |mut s: ResMut<Speed>| {
                if let Some(t) = s.start.take() {
                    s.sum += t.elapsed().as_secs_f32() * 1000.0;
                }
            })
            .add_systems(Update, (spawn, measure, show).chain());
    }
}

fn spawn(mut commands: Commands, font: Option<Res<StateFont>>, server: Res<AssetServer>, line: Query<(), With<Line>>) {
    let Some(font) = font else { return };
    if !line.is_empty() || std::env::var("WALK_SHOTS").is_ok() {
        return;
    }
    commands.spawn((
        Line,
        Text::new(""),
        TextFont::from(server.load::<Font>(font.0.clone())).with_font_size(13.0),
        TextLayout::justify(Justify::Right),
        TextColor(Color::srgba(1.0, 0.95, 0.86, 0.8)),
        Node { position_type: PositionType::Absolute, right: px(16), top: px(14), ..default() },
    ));
}

fn measure(time: Res<Time<Real>>, mut s: ResMut<Speed>) {
    let k = 0.06;
    s.frame += (time.delta_secs() * 1000.0 - s.frame) * k;
    s.physics += (s.sum - s.physics) * k;
    s.sum = 0.0;
}

fn show(
    s: Res<Speed>,
    view: Res<View>,
    ready: Res<WalkReady>,
    walk: Option<Res<Walk>>,
    player: Query<&Transform, With<Player>>,
    time: Res<Time>,
    mut every: Local<f32>,
    (driving, cars, tows, auto, say): (Res<Driving>, Query<&Vehicle>, Query<(Entity, &Towed)>, Res<Cruise>, Res<Notice>),
    mut line: Query<(&mut Text, &mut Visibility), With<Line>>,
) {
    *every -= time.delta_secs();
    let (Ok((mut text, mut shown)), Ok(p), Some(w)) = (line.single_mut(), player.single(), walk) else { return };
    // на кадре заставки надписей нет: его удобно снять с экрана
    shown.set_if_neq(if view.quiet || view.photo == 1.0 && ready.0 { Visibility::Hidden } else { Visibility::Inherited });
    if (*every > 0.0 && !say.is_changed()) || !ready.0 {
        return;
    }
    *every = 0.25;
    let place = w
        .0
        .starts
        .iter()
        .map(|s| (s, (s.2 - p.translation).length()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, d)| *d < 70.0)
        .map(|(s, _)| s.1.as_str())
        .unwrap_or("Долина");
    let note = if say.text.is_empty() { String::new() } else { format!("{}\n", say.text) };
    let edge = w.0.near_edge(p.translation, 9.0);
    let list: Vec<_> = w.0.starts.iter().enumerate().map(|(i, s)| format!("{} {}", i + 1, s.1.to_lowercase())).collect();
    if let Some(v) = driving.car.and_then(|c| cars.get(c).ok()) {
        text.0 = format!(
            "{note}{place}\n{:.0} кадров/с, физика {:.1} мс\n{:.0} км/ч{}\nW — газ, S — тормоз и назад, A D — руль, Пробел — ручник\nV — из кабины или сзади, T — вернуть на дорогу, E — встать\nC — {}, G — {}",
            1000.0 / s.frame.max(0.01),
            s.physics,
            v.speed.abs() * 3.6,
            if auto.car.is_some() { ", дом едет сам" } else { "" },
            if tows.iter().any(|(_, t)| Some(t.by) == driving.car) { "расцепить дома" } else { "сцепить с домом рядом" },
            if auto.car.is_some() { "вести самому" } else { "дом едет сам" },
        );
        return;
    }
    if driving.wheel.is_some() {
        text.0 = format!("{note}{place}\nРулит передний дом, здесь руль отключён\nC — расцепить дома, E — встать");
        return;
    }
    text.0 = format!(
        "{note}{place}\n{:.0} кадров/с, физика {:.1} мс\nV — вид, F — облёт{}, H — спрятать надписи\n0 — кадр заставки, {}{}",
        1000.0 / s.frame.max(0.01),
        s.physics,
        if view.fly { " (выйти)" } else { "" },
        list.join(", "),
        if edge { "\nДальше карта ещё не построена" } else { "" },
    );
}
