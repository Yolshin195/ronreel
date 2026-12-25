//! Реплика на экране: облачко над головой, а если говорящего не видно — строка
//! внизу с его именем.

use bevy::prelude::*;
use dusk_walk::hud::StateFont;
use dusk_walk::view::WalkCamera;

use crate::mind::Mind;
use crate::Resident;

/// Чьё облачко.
#[derive(Component)]
pub struct Bubble(Entity);

const WIDTH: f32 = 360.0;

#[allow(clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    font: Option<Res<StateFont>>,
    server: Res<AssetServer>,
    all: Query<(Entity, &Mind, &GlobalTransform, &Resident)>,
    cam: Query<(&Camera, &GlobalTransform), With<WalkCamera>>,
    mut box_: Query<(&Bubble, &mut Node, &mut Visibility, &ComputedNode, &Children)>,
    mut texts: Query<&mut Text>,
) {
    let (Some(font), Ok((cam, eye))) = (font, cam.single()) else { return };
    for (e, mind, at, who) in &all {
    let Some((_, mut node, mut vis, size, kids)) = box_.iter_mut().find(|b| b.0.0 == e) else {
        commands.spawn((
            Bubble(e),
            Node { position_type: PositionType::Absolute, max_width: px(WIDTH), padding: UiRect::axes(px(14), px(9)), border_radius: BorderRadius::all(px(14)), ..default() },
            BackgroundColor(Color::srgba(0.13, 0.09, 0.12, 0.86)),
            Visibility::Hidden,
            children![(
                Text::new(""),
                TextFont::from(server.load::<Font>(font.0.clone())).with_font_size(17.0),
                TextColor(Color::srgb(1.0, 0.94, 0.84)),
            )],
        ));
        continue;
    };
    let Some(line) = &mind.line else {
        vis.set_if_neq(Visibility::Hidden);
        continue;
    };
    vis.set_if_neq(Visibility::Inherited);
    let screen = cam.logical_viewport_size().unwrap_or(Vec2::new(1280.0, 720.0));
    let own = size.size() * size.inverse_scale_factor();
    let head = at.translation() + Vec3::Y * 0.95;
    let ahead = (head - eye.translation()).dot(*eye.forward()) > 0.3;
    let over = cam.world_to_viewport(eye, head).ok().filter(|p| ahead && p.x > 0.0 && p.x < screen.x && p.y > 20.0 && p.y < screen.y);
    let seen = over.is_some();
    let corner = match over {
        Some(p) => p - Vec2::new(own.x / 2.0, own.y + 8.0),
        None => Vec2::new((screen.x - own.x) / 2.0, screen.y - own.y - 90.0),
    };
    node.left = px(corner.x.clamp(8.0, (screen.x - own.x - 8.0).max(8.0)));
    node.top = px(corner.y.clamp(8.0, (screen.y - own.y - 8.0).max(8.0)));
    let want = if seen { line.text.clone() } else { format!("{}: {}", who.title, line.text) };
    for k in kids.iter() {
        if let Ok(mut t) = texts.get_mut(k)
            && t.0 != want
        {
            t.0 = want.clone();
        }
    }
    }
}
