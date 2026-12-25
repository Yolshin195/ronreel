//! Вечернее небо как на заставке: купол с закатом и звёздами, низкое солнце, дымка.

use bevy::asset::RenderAssetUsages;
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal};

use crate::walk::Eyes;

/// Откуда светит солнце.
pub const SUN: Vec3 = Vec3::new(0.80, 0.30, 0.52);
const RAMP: [(f32, u32); 8] = [
    (-0.2, 0xC98A76), (0.0, 0xF7A267), (0.05, 0xF58E63), (0.12, 0xDB7078),
    (0.20, 0x96608F), (0.32, 0x535694), (0.5, 0x2C4180), (1.0, 0x1B2552),
];

#[derive(Component)]
struct Dome;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb_u8(0x96, 0x60, 0x8F)))
            .insert_resource(GlobalAmbientLight { color: Color::srgb_u8(0xC9, 0xB4, 0xE8), brightness: 700.0, ..default() })
            .insert_resource(DirectionalLightShadowMap { size: if cfg!(target_arch = "wasm32") { 2048 } else { 4096 } })
            .add_systems(Startup, spawn)
            .add_systems(PostUpdate, follow.before(TransformSystems::Propagate));
    }
}

fn hex(c: u32) -> Vec3 {
    let l = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

pub fn sky_color(d: Vec3) -> Vec3 {
    let mut c = hex(RAMP[RAMP.len() - 1].1);
    for w in RAMP.windows(2) {
        if d.y <= w[1].0 {
            let t = ((d.y - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            c = hex(w[0].1).lerp(hex(w[1].1), t);
            break;
        }
    }
    let s = Vec3::new(SUN.x, 0.07, SUN.z).normalize();
    let a = d.dot(s).max(0.0);
    c = c.lerp(hex(0xFF9E62) * 1.15, a.powi(10) * 0.6).lerp(hex(0xFFD08C) * 1.5, a.powi(120) * 0.9);
    if a > 0.9988 { hex(0xFFE9B8) * 6.0 } else { c }
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let (nx, ny) = (160usize, 90usize);
    let (mut pos, mut col, mut idx) = (vec![], vec![], vec![]);
    for j in 0..=ny {
        let e = -0.2 + 1.2 * (j as f32 / ny as f32).powf(1.7);
        for i in 0..=nx {
            let a = i as f32 / nx as f32 * std::f32::consts::TAU;
            let r = (1.0 - e * e).max(0.0).sqrt();
            let d = Vec3::new(r * a.cos(), e, r * a.sin());
            pos.push((d * 400.0).to_array());
            let c = sky_color(d);
            col.push([c.x, c.y, c.z, 1.0]);
            if i < nx && j < ny {
                let p = (j * (nx + 1) + i) as u32;
                let q = p + nx as u32 + 1;
                idx.extend([p, p + 1, q, p + 1, q + 1, q]);
            }
        }
    }
    // звёзды: крошечные ромбы, гуще к зениту
    let mut h = 17u32;
    let mut rnd = || {
        h = h.wrapping_mul(1664525).wrapping_add(1013904223);
        (h >> 8) as f32 / 16777216.0
    };
    for _ in 0..420 {
        let (e, a, s) = (0.24 + 0.76 * rnd().powf(0.8), rnd() * std::f32::consts::TAU, 0.35 + 0.75 * rnd());
        let r = (1.0 - e * e).max(0.0).sqrt();
        let d = Vec3::new(r * a.cos(), e, r * a.sin());
        let (u, w) = d.any_orthonormal_pair();
        let b = pos.len() as u32;
        let k = ((e - 0.2) / 0.4).clamp(0.15, 1.0) * 1.6;
        for q in [u, w, -u, -w] {
            pos.push((d * 395.0 + q * s).to_array());
            col.push([k, k, k * 0.92, 1.0]);
        }
        idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    let n = vec![[0.0, 1.0, 0.0]; pos.len()];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    commands.spawn((
        Dome,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(mats.add(StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..default() })),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    ));
    commands.spawn((
        DirectionalLight { illuminance: 9000.0, color: Color::srgb_u8(0xFF, 0xBE, 0x86), shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder {
            num_cascades: if cfg!(target_arch = "wasm32") { 1 } else { 3 },
            first_cascade_far_bound: 9.0,
            maximum_distance: if cfg!(target_arch = "wasm32") { 26.0 } else { 60.0 },
            ..default()
        }
        .build(),
        Transform::from_translation(SUN * 40.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Eyes,
        Camera3d::default(),
        Projection::from(PerspectiveProjection { fov: 68f32.to_radians(), near: 0.03, far: 900.0, ..default() }),
        Transform::from_xyz(0.0, 1.6, 12.0).looking_at(Vec3::new(0.0, 1.6, 0.0), Vec3::Y),
        Hdr,
        Tonemapping::AcesFitted,
        ColorGrading {
            global: ColorGradingGlobal { exposure: 0.75, post_saturation: 1.12, ..default() },
            ..default()
        },
        Bloom { intensity: 0.16, ..Bloom::NATURAL },
        DistanceFog { color: Color::srgb_u8(0xD9, 0x8A, 0x86), falloff: FogFalloff::Linear { start: 30.0, end: 330.0 }, ..default() },
    ));
}

fn follow(eye: Query<&Transform, (With<Eyes>, Without<Dome>)>, mut dome: Query<&mut Transform, With<Dome>>) {
    if let (Ok(e), Ok(mut d)) = (eye.single(), dome.single_mut()) {
        d.translation = e.translation.with_y(0.0);
    }
}
