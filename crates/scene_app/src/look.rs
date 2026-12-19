//! Студийный вид кадра из блока `look` файла сцены: HDR, тонмаппинг,
//! цветокоррекция, bloom, туман, глубина резкости, виньетка, AO, тени.

use bevy::anti_alias::smaa::Smaa;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, ShadowFilteringMethod};
use bevy::pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::camera::Hdr;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use scene_core::look::{CameraMotion, Look, Tonemap};
use scene_core::V3;

use crate::scene::srgb;

/// Фокус глубины резкости: `None` — на цель камеры.
#[derive(Component)]
pub struct AutoFocus(pub Option<f32>);

/// Движение камеры (наезд и покачивание).
#[derive(Component, Clone, Copy)]
pub struct Motion(pub CameraMotion);

/// Включает на камере все эффекты из `look`.
pub fn apply_to_camera(commands: &mut Commands, camera: Entity, look: &Look, background: V3) {
    let mut e = commands.entity(camera);
    e.insert((
        Hdr,
        match look.tonemapping {
            Tonemap::None => Tonemapping::None,
            Tonemap::Reinhard => Tonemapping::Reinhard,
            Tonemap::AcesFitted => Tonemapping::AcesFitted,
            Tonemap::AgX => Tonemapping::AgX,
            Tonemap::TonyMcMapface => Tonemapping::TonyMcMapface,
            Tonemap::BlenderFilmic => Tonemapping::BlenderFilmic,
        },
        grading(look),
        if look.soft_shadows { ShadowFilteringMethod::Gaussian } else { ShadowFilteringMethod::Hardware2x2 },
    ));
    if let Some(b) = look.bloom {
        e.insert(Bloom { intensity: b.intensity, ..Bloom::NATURAL });
    }
    if let Some(f) = &look.fog {
        let c = f.color.as_ref().map(|c| c.rgb()).unwrap_or(background);
        e.insert(DistanceFog {
            color: srgb(c),
            falloff: FogFalloff::Linear { start: f.start, end: f.end },
            ..default()
        });
    }
    if let Some(d) = look.dof {
        e.insert((
            DepthOfField {
                mode: DepthOfFieldMode::Gaussian,
                aperture_f_stops: d.aperture / 20.0,
                max_circle_of_confusion_diameter: 24.0,
                ..default()
            },
            AutoFocus(d.focus),
        ));
    }
    if let Some(v) = look.vignette {
        e.insert(Vignette { intensity: v.intensity, radius: v.radius, smoothness: 2.0, ..default() });
    }
    if look.ao {
        // AO не работает со сглаживанием MSAA: сглаживаем SMAA.
        e.insert((
            ScreenSpaceAmbientOcclusion { radius: 0.6, ..default() },
            Msaa::Off,
            Smaa::default(),
        ));
    }
    if let Some(m) = look.camera {
        e.insert(Motion(m));
    }
}

fn grading(look: &Look) -> ColorGrading {
    let g = look.grading;
    let section = ColorGradingSection { contrast: g.contrast, ..default() };
    ColorGrading {
        global: ColorGradingGlobal {
            exposure: look.exposure,
            temperature: g.temperature,
            post_saturation: g.saturation,
            ..default()
        },
        shadows: section,
        midtones: section,
        highlights: section,
    }
}

/// Направленный свет с тенями высокого разрешения на ближнем плане.
pub fn sun(illuminance: f32, color: V3, shadows: bool) -> impl Bundle {
    (
        DirectionalLight { illuminance, color: srgb(color), shadow_maps_enabled: shadows, ..default() },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            first_cascade_far_bound: 9.0,
            maximum_distance: 30.0,
            ..default()
        }
        .build(),
    )
}

/// Размер карты теней.
pub fn shadow_map() -> DirectionalLightShadowMap {
    DirectionalLightShadowMap { size: 4096 }
}
