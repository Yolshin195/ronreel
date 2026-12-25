//! Подсказки на экране. Подсказка — ещё и кнопка: на телефоне по ней тапают.

use bevy::input::touch::Touches;
use bevy::prelude::*;

use crate::home::Loading;
use crate::walk::{Act, Focus};

#[derive(Component)]
struct Hint;
#[derive(Component)]
struct HintText;
#[derive(Component)]
struct Help;

pub struct HudPlugin {
    /// Шрифт с кириллицей.
    pub font: String,
}

#[derive(Resource)]
struct FontPath(String);

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(FontPath(self.font.clone())).add_systems(Startup, spawn).add_systems(Update, update);
    }
}

fn spawn(mut commands: Commands, server: Res<AssetServer>, font: Res<FontPath>) {
    let font: Handle<Font> = server.load(font.0.clone());
    commands.spawn((
        Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(5), height: px(5), margin: UiRect::all(px(-2.5)), border_radius: BorderRadius::MAX, ..default() },
        BackgroundColor(Color::srgba(1.0, 0.96, 0.86, 0.7)),
    ));
    commands
        .spawn(Node { position_type: PositionType::Absolute, width: percent(100), bottom: percent(9), justify_content: JustifyContent::Center, ..default() })
        .with_children(|p| {
            p.spawn((
                Hint,
                Visibility::Hidden,
                Node { padding: UiRect::axes(px(22), px(12)), border_radius: BorderRadius::all(px(24)), ..default() },
                BackgroundColor(Color::srgba(0.13, 0.10, 0.20, 0.78)),
            ))
            .with_children(|b| {
                b.spawn((HintText, Text::new(""), TextFont::from(font.clone()).with_font_size(20.0), TextColor(Color::srgb(1.0, 0.93, 0.78))));
            });
        });
    commands.spawn((
        Help,
        Text::new("Загружаю…"),
        TextFont::from(font).with_font_size(14.0),
        TextColor(Color::srgba(1.0, 0.95, 0.86, 0.85)),
        Node { position_type: PositionType::Absolute, left: px(16), top: px(14), ..default() },
    ));
}

#[allow(clippy::too_many_arguments)]
fn update(
    focus: Res<Focus>,
    loading: Res<Loading>,
    time: Res<Time>,
    mut shown: Local<f32>,
    mut touch: Local<bool>,
    mut hint: Query<(&mut Visibility, &ComputedNode, &UiGlobalTransform), With<Hint>>,
    touches: Res<Touches>,
    window: Query<&Window>,
    mut text: Query<&mut Text, (With<HintText>, Without<Help>)>,
    mut help: Query<(&mut Text, &mut TextColor), With<Help>>,
    mut acts: MessageWriter<Act>,
) {
    if touches.any_just_pressed() && !*touch {
        *touch = true;
        *shown = 0.0;
    }
    if let Ok((mut v, node, at)) = hint.single_mut() {
        v.set_if_neq(if focus.label.is_empty() || !loading.done() { Visibility::Hidden } else { Visibility::Inherited });
        let k = window.single().map(|w| w.scale_factor()).unwrap_or(1.0);
        if !focus.label.is_empty() && touches.iter_just_pressed().any(|t| node.contains_point(*at, t.position() * k)) {
            acts.write(Act);
        }
    }
    if focus.is_changed()
        && let Ok(mut t) = text.single_mut()
    {
        // на телефоне клавиши нет: подсказка сама кнопка
        t.0 = if *touch { focus.label.clone() } else { format!("E   {}", focus.label) };
    }
    let Ok((mut t, mut c)) = help.single_mut() else { return };
    if loading.done() {
        if *shown == 0.0 {
            t.0 = if *touch {
                "Слева веди пальцем — идти, справа — смотреть. Подсказка внизу — кнопка".into()
            } else {
                "WASD — идти, мышь — смотреть, E — действие, Shift — бегом, Пробел — прыжок".into()
            };
        }
        *shown += time.delta_secs();
        c.0 = Color::srgba(1.0, 0.95, 0.86, (0.85 * (14.0 - *shown)).clamp(0.0, 0.85));
    } else if loading.total > 0 {
        t.0 = format!("Загружаю… {} из {}", loading.ready, loading.total);
    }
}
