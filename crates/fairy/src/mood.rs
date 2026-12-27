//! Свет места. Подходишь к лесу — закат долины плавно становится золотым
//! утром под кронами: другое солнце, дымка и небо. Ушёл — всё как было.
//! Долина с её красками остаётся нетронутой, пока зритель не у леса.

use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder};
use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use dusk_walk::view::WalkCamera;
use dusk_world::def::{Hex, Style};
use dusk_world::material::{DuskMaterial, SkyMaterial};
use dusk_world::DuskAssets;

use crate::land::{edge, CENTER};
use crate::material::{Air, AirMaterial, FairyMaterial};
use crate::noise::{rgb, ss};

/// Откуда светит лесное солнце: вправо от −Z и над горизонтом, градусы.
pub const SUN: (f32, f32) = (30.0, 33.0);

pub fn sun_dir() -> Vec3 {
    let (a, e) = (SUN.0.to_radians(), SUN.1.to_radians());
    Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
}

/// Материалы места.
#[derive(Resource, Clone)]
pub struct FairyAssets {
    pub paint: Handle<FairyMaterial>,
    pub air: [Handle<AirMaterial>; 4],
    pub base: f32,
}

pub fn air(k: f32, base: f32) -> Air {
    let c = |h: u32, m: f32| (rgb(h) * m).extend(0.0);
    Air {
        sun: sun_dir().extend(k),
        fog0: (rgb(0x4f837c) * 0.52).extend(100.0),
        fog1: c(0xb0b487, 0.80),
        fog2: c(0xffe6ae, 1.35),
        up: c(0xccd2bc, 0.80),
        down: c(0x9c8058, 0.46),
        far: c(0x8d6f86, 0.42),
        a: Vec4::new(base, 0.60, 9.0, 1.15),
    }
}

/// Небо и дымка долины, какими их видно из леса.
fn forest(s: &Style) -> Style {
    let h = |x: &str| Hex(x.into());
    let mut f = s.clone();
    let sky = ["#FFF2CC", "#FCECC0", "#F6E6BC", "#EAE2C0", "#D8DEC4", "#C0D4C6", "#A4C6C4"];
    for (i, (_, c)) in f.sky.iter_mut().enumerate() {
        *c = h(sky[i.min(sky.len() - 1)]);
    }
    f.ground = h("#4A5A32");
    f.sun_azimuth = 24.0;
    f.sun_height = 16.0;
    f.sun_glow = 1.5;
    f.halo = (h("#FFEDB0"), h("#FFF6D8"));
    f.stars = 0.0;
    f.haze = (h("#7E9C8C"), h("#D8D6A6"), h("#FFF0BC"));
    f.haze_distance = 42.0;
    f.haze_mist = 0.4;
    f
}

fn mix(a: &Style, b: &Style, k: f32) -> Style {
    let c = |x: &Hex, y: &Hex| {
        let v = x.linear().lerp(y.linear(), k);
        Hex(Srgba::from(LinearRgba::rgb(v.x, v.y, v.z)).to_hex())
    };
    let f = |x: f32, y: f32| x + (y - x) * k;
    // дальность дымки меняем по доле, а не по метрам: от 4 км до 90 м
    let far = (f(a.haze_distance.ln(), b.haze_distance.ln())).exp();
    Style {
        sky: a.sky.iter().zip(&b.sky).map(|(x, y)| (x.0, c(&x.1, &y.1))).collect(),
        ground: c(&a.ground, &b.ground),
        sun_azimuth: f(a.sun_azimuth, b.sun_azimuth),
        sun_height: f(a.sun_height, b.sun_height),
        sun_size: a.sun_size,
        sun_glow: f(a.sun_glow, b.sun_glow),
        halo: (c(&a.halo.0, &b.halo.0), c(&a.halo.1, &b.halo.1)),
        stars: f(a.stars, b.stars),
        haze: (c(&a.haze.0, &b.haze.0), c(&a.haze.1, &b.haze.1), c(&a.haze.2, &b.haze.2)),
        haze_distance: far,
        haze_mist: f(a.haze_mist, b.haze_mist),
        haze_bottom: a.haze_bottom,
        glow: a.glow,
        fire: a.fire,
    }
}

/// Солнце и цвет кадра долины, как они были.
#[derive(Component)]
pub struct Was(DirectionalLight, Transform, CascadeShadowConfig);
#[derive(Component)]
pub struct WasGrading(ColorGrading);

/// Насколько зритель в лесу. Меняется ступенями: каждая правка материала
/// долины заставляет Bevy перепроверить все её предметы.
#[derive(Resource, Default)]
pub struct Mood {
    pub k: f32,
    shown: Option<i32>,
}

const STEPS: f32 = 24.0;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn blend(
    mut commands: Commands,
    mut mood: ResMut<Mood>,
    ours: Option<Res<FairyAssets>>,
    world: Option<Res<DuskAssets>>,
    mut cam: Query<(Entity, &GlobalTransform, &mut ColorGrading, Option<&WasGrading>), With<WalkCamera>>,
    mut suns: Query<(Entity, &mut DirectionalLight, &mut Transform, &mut CascadeShadowConfig, Option<&Was>)>,
    (mut dusk, mut skies): (ResMut<Assets<DuskMaterial>>, ResMut<Assets<SkyMaterial>>),
    (mut paints, mut airs): (ResMut<Assets<FairyMaterial>>, ResMut<Assets<AirMaterial>>),
) {
    let (Some(ours), Some(world), Ok((cam_e, eye, mut grading, was_grading))) = (ours, world, cam.single_mut()) else { return };
    let p = eye.translation();
    let q = Vec2::new(p.x, p.z) - CENTER;
    let goal = (1.0 - ss(0.92, 1.30, edge(q))) * (1.0 - ss(45.0, 90.0, p.y - ours.base));
    mood.k = goal;
    let step = (goal * STEPS).round() as i32;
    if mood.shown == Some(step) || (mood.shown.is_none() && step == 0) {
        return;
    }
    mood.shown = Some(step);
    let k = step as f32 / STEPS;

    let a = air(k, ours.base);
    if let Some(mut m) = paints.get_mut(&ours.paint) {
        m.extension.air = a;
    }
    for h in &ours.air {
        if let Some(mut m) = airs.get_mut(h) {
            m.air = a;
        }
    }
    let style = if step == 0 { world.style().clone() } else { mix(world.style(), &forest(world.style()), k) };
    world.restyle(&style, k, &mut dusk, &mut skies);

    for (e, mut l, mut t, mut c, was) in &mut suns {
        let first;
        let was = match was {
            Some(w) => w,
            None => {
                first = Was(l.clone(), *t, c.clone());
                commands.entity(e).insert(Was(l.clone(), *t, c.clone()));
                &first
            }
        };
        let (l0, t0, c0) = (&was.0, &was.1, &was.2);
        if l0.shadow_maps_enabled {
            let d = t0.forward().lerp(-sun_dir(), k).normalize_or(Vec3::NEG_Y);
            *t = Transform::default().looking_to(d, Vec3::Y);
            l.illuminance = l0.illuminance + (13_500.0 - l0.illuminance) * k;
            l.color = l0.color.mix(&Color::srgb(1.0, 0.88, 0.66), k);
            *c = if k > 0.5 {
                CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 9.0, maximum_distance: 72.0, ..default() }.build()
            } else {
                c0.clone()
            };
        } else {
            l.illuminance = l0.illuminance * (1.0 - 0.15 * k);
            l.color = l0.color.mix(&Color::srgb(0.72, 0.88, 0.80), k);
        }
        if step == 0 {
            *t = *t0;
        }
    }

    let g0 = match was_grading {
        Some(w) => w.0.clone(),
        None => {
            commands.entity(cam_e).insert(WasGrading(grading.clone()));
            grading.clone()
        }
    };
    let mut g = g0.clone();
    g.global.exposure += (0.32 - g0.global.exposure) * k;
    g.global.post_saturation += (1.08 - g0.global.post_saturation) * k;
    for c in [&mut g.shadows, &mut g.midtones, &mut g.highlights] {
        c.contrast += (1.035 - c.contrast) * k;
    }
    *grading = g;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valley_style_is_the_zero_of_the_mix() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/worlds/dusk/dusk.world.ron");
        let text = std::fs::read_to_string(p).unwrap();
        assert!(text.contains("haze_distance"));
        let a = Style { sky: vec![(0.0, Hex("#F7A267".into())), (1.0, Hex("#1B2552".into()))], ground: Hex("#3A4A3A".into()), sun_azimuth: 10.6, sun_height: 4.2, sun_size: 1.7, sun_glow: 5.0, halo: (Hex("#FF9E62".into()), Hex("#FFD08C".into())), stars: 1.0, haze: (Hex("#5E6CA2".into()), Hex("#EA8C70".into()), Hex("#FFC68A".into())), haze_distance: 4000.0, haze_mist: 1.0, haze_bottom: -50.0, glow: 1.75, fire: 1.7 };
        let m = mix(&a, &forest(&a), 0.0);
        assert_eq!(m.sky, a.sky);
        assert!((m.haze_distance - 4000.0).abs() < 1.0);
        assert!((mix(&a, &forest(&a), 1.0).haze_distance - 42.0).abs() < 0.1);
    }
}
