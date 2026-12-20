//! Небо-купол из блока `look.sky`: плавный переход от зенита к горизонту,
//! солнце с ореолом (ярче 1 — светится через bloom). Купол без освещения,
//! без тумана и теней, всегда вокруг камеры.

use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use scene_core::look::SkyDef;

use crate::outline::Outlined;

/// Купол неба: двигается вместе с камерой.
#[derive(Component)]
pub struct SkyDome;

const RADIUS: f32 = 800.0;

fn lin(c: (f32, f32, f32)) -> Vec3 {
    let l = Color::srgb(c.0, c.1, c.2).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Цвет неба в направлении `d` (единичный вектор, Y вверх), линейный RGB.
pub fn sky_color(sky: &SkyDef, d: Vec3) -> Vec3 {
    let top = lin(sky.top.rgb());
    let hor = lin(sky.horizon.rgb());
    let e = d.y;
    let mut c = if e >= 0.0 {
        hor.lerp(top, e.max(0.0).powf(0.55))
    } else {
        let g = sky.ground.as_ref().map(|g| lin(g.rgb())).unwrap_or(hor * 0.6);
        hor.lerp(g, smoothstep(0.0, 0.25, -e))
    };
    if let Some(sun) = &sky.sun {
        let s = Vec3::new(sun.direction.0, sun.direction.1, sun.direction.2).normalize_or_zero();
        let col = lin(sun.color.rgb());
        let ang = d.dot(s).clamp(-1.0, 1.0).acos();
        let r = (sun.size * 0.5).to_radians();
        // диск, близкий ореол и широкое тёплое свечение у горизонта
        let disc = 1.0 - smoothstep(r * 0.85, r * 1.15, ang);
        let halo = (-ang / (r * 3.0)).exp();
        let wide = (-ang / 0.55).exp() * (1.0 - smoothstep(0.0, 0.6, e.abs()));
        c = c.lerp(col * sun.glow, disc) + col * (halo * sun.glow * 0.18 + wide * 0.55);
    }
    c
}

pub fn dome_mesh(sky: &SkyDef) -> Mesh {
    let (nx, ny) = (192usize, 96usize);
    let mut pos = Vec::with_capacity((nx + 1) * (ny + 1));
    let mut col = Vec::with_capacity((nx + 1) * (ny + 1));
    for j in 0..=ny {
        // больше колец у горизонта
        let v = j as f32 / ny as f32;
        let lat = (v * 2.0 - 1.0).signum() * (v * 2.0 - 1.0).abs().powf(1.6) * std::f32::consts::FRAC_PI_2;
        for i in 0..=nx {
            let lon = i as f32 / nx as f32 * std::f32::consts::TAU;
            let d = Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin());
            pos.push((d * RADIUS).to_array());
            let c = sky_color(sky, d);
            col.push([c.x, c.y, c.z, 1.0]);
        }
    }
    let mut idx = Vec::with_capacity(nx * ny * 6);
    for j in 0..ny {
        for i in 0..nx {
            let a = (j * (nx + 1) + i) as u32;
            let b = a + (nx + 1) as u32;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let normals: Vec<[f32; 3]> = pos.iter().map(|p| (-Vec3::from_array(*p).normalize()).to_array()).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sky: &SkyDef,
) {
    commands.spawn((
        Name::new("sky"),
        SkyDome,
        Mesh3d(meshes.add(dome_mesh(sky))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        Outlined,
    ));
}

/// Купол всегда с центром в камере — до него не дойти.
pub fn follow_camera(
    cam: Query<&GlobalTransform, With<crate::scene::CameraRig>>,
    mut dome: Query<&mut Transform, With<SkyDome>>,
) {
    let Some(c) = cam.iter().next() else { return };
    for mut t in &mut dome {
        t.translation = c.translation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_core::look::SkySun;

    fn sky() -> SkyDef {
        SkyDef {
            top: (0.2, 0.3, 0.6).into(),
            horizon: (1.0, 0.7, 0.5).into(),
            ground: None,
            sun: Some(SkySun { direction: (1.0, 0.1, 0.0), color: (1.0, 0.8, 0.5).into(), size: 3.0, glow: 6.0 }),
        }
    }

    #[test]
    fn zenith_is_top_and_sun_is_bright() {
        let s = sky();
        let z = sky_color(&s, Vec3::Y);
        assert!((z - lin((0.2, 0.3, 0.6))).length() < 0.02);
        let sun = sky_color(&s, Vec3::new(1.0, 0.1, 0.0).normalize());
        assert!(sun.x > 3.0);
        let away = sky_color(&s, Vec3::new(-1.0, 0.1, 0.0).normalize());
        assert!(away.x < 1.0);
    }

    #[test]
    fn dome_has_colors() {
        let m = dome_mesh(&sky());
        assert!(m.attribute(Mesh::ATTRIBUTE_COLOR).is_some());
    }
}
