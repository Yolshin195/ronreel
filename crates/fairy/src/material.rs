//! Материалы места. Всё твёрдое и живое рисуется одним: вид поверхности — в
//! альфе цвета вершины, рисунок коры, досок, соломы и камня считает
//! `fairy.wesl`. Второй — воздух: лучи, дымка между стволами, светлячки.

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

/// Свет и дымка леса; порядок полей — как в `common.wesl`.
#[derive(ShaderType, Clone, Copy, Debug, Default, Reflect)]
pub struct Air {
    /// Направление на солнце; w — насколько мы в лесу (0..1).
    pub sun: Vec4,
    /// Дымка: в стороне от солнца, посередине, к солнцу; w первого — дальность.
    pub fog0: Vec4,
    pub fog1: Vec4,
    pub fog2: Vec4,
    /// Рассеянный свет сверху, снизу и как он выглядит издали, из долины.
    pub up: Vec4,
    pub down: Vec4,
    pub far: Vec4,
    /// Высота земли, густота у земли, откуда дымка, яркость окон.
    pub a: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct FairyExt {
    #[uniform(100)]
    pub air: Air,
}

impl MaterialExtension for FairyExt {
    fn vertex_shader() -> ShaderRef {
        "embedded://fairy/fairy.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://fairy/fairy.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://fairy/prepass.wesl".into()
    }
}

pub type FairyMaterial = ExtendedMaterial<StandardMaterial, FairyExt>;

pub fn fairy_material(air: Air) -> FairyMaterial {
    FairyMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.85,
            reflectance: 0.3,
            double_sided: true,
            cull_mode: None,
            diffuse_transmission: 0.5,
            ..default()
        },
        extension: FairyExt { air },
    }
}

/// Лучи (0), дымка между стволами (1), светлячки и пыльца (2), дым из трубы (3).
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct AirMaterial {
    #[uniform(0)]
    pub air: Air,
    #[uniform(1)]
    pub what: Vec4,
}

impl Material for AirMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://fairy/air.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://fairy/air.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.what.x == 0.0 || self.what.x == 2.0 { AlphaMode::Add } else { AlphaMode::Blend }
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}
