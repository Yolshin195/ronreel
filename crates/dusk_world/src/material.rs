//! Материалы мира. Почти всё рисуется одним: земля, дома, деревья, вода,
//! окна и пламя отличаются только альфой цвета вершины (см. `dusk.wesl`),
//! поэтому Bevy собирает их в общие пачки.

use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::asset::RenderAssetUsages;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use crate::def::Style;

/// Параметры шейдеров: порядок полей — как в `common.wesl`.
#[derive(ShaderType, Clone, Copy, Debug, Default, Reflect)]
pub struct DuskUniform {
    pub sky: [Vec4; 8],
    pub halo0: Vec4,
    pub halo1: Vec4,
    pub sun: Vec4,
    pub haze0: Vec4,
    pub haze1: Vec4,
    pub haze2: Vec4,
    pub a: Vec4,
    pub b: Vec4,
}

impl DuskUniform {
    pub fn new(s: &Style, time: f32) -> Self {
        let mut sky = [Vec4::ZERO; 8];
        let last = s.sky.last().map(|(p, c)| c.linear().extend(*p)).unwrap_or(Vec4::ONE);
        for (i, v) in sky.iter_mut().enumerate() {
            // незанятые точки стоят выше зенита и повторяют последний цвет
            *v = s.sky.get(i).map(|(p, c)| c.linear().extend(*p)).unwrap_or(last.truncate().extend(1.0 + i as f32));
        }
        Self {
            sky,
            halo0: s.halo.0.linear().extend(0.0),
            halo1: s.halo.1.linear().extend(0.0),
            sun: s.sun_dir().extend(s.sun_size.to_radians()),
            haze0: s.haze.0.linear().extend(0.0),
            haze1: s.haze.1.linear().extend(0.0),
            haze2: s.haze.2.linear().extend(0.0),
            a: Vec4::new(s.haze_distance, s.haze_mist, s.haze_bottom, time),
            b: Vec4::new(s.glow, s.fire, s.sun_glow, s.stars),
        }
    }
}

/// Добавка к `StandardMaterial`.
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct DuskExt {
    #[uniform(100)]
    pub dusk: DuskUniform,
}

impl MaterialExtension for DuskExt {
    fn vertex_shader() -> ShaderRef {
        "embedded://dusk_world/dusk.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://dusk_world/dusk.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://dusk_world/prepass.wesl".into()
    }
}

/// Материал мира.
pub type DuskMaterial = ExtendedMaterial<StandardMaterial, DuskExt>;

pub fn dusk_material(u: DuskUniform) -> DuskMaterial {
    DuskMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.85,
            reflectance: 0.3,
            double_sided: true,
            cull_mode: None,
            // включает расчёт света насквозь; сколько — решает шейдер
            diffuse_transmission: 0.45,
            ..default()
        },
        extension: DuskExt { dusk: u },
    }
}

/// Купол неба.
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct SkyMaterial {
    #[uniform(0)]
    pub dusk: DuskUniform,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://dusk_world/sky.wesl".into()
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

/// Дым (0), искры (1), светлячки (2).
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct ParticleMaterial {
    #[uniform(0)]
    pub dusk: DuskUniform,
    #[uniform(1)]
    pub what: Vec4,
}

impl Material for ParticleMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://dusk_world/particles.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://dusk_world/particles.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Сетка частиц: `n` шариков в начале координат, в uv — фаза и случайность.
pub fn particle_mesh(n: usize, detail: u32) -> Mesh {
    let unit = Sphere::new(1.0).mesh().ico(detail).expect("малая детализация");
    let Some(VertexAttributeValues::Float32x3(p)) = unit.attribute(Mesh::ATTRIBUTE_POSITION) else { unreachable!() };
    let idx: Vec<u32> = unit.indices().map(|i| i.iter().map(|x| x as u32).collect()).unwrap_or_default();
    let (mut pos, mut uv, mut out) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let base = pos.len() as u32;
        let phase = i as f32 / n as f32;
        let seed = (i as f32 * 0.618_034 + 0.137).fract();
        pos.extend_from_slice(p);
        uv.extend(std::iter::repeat_n([phase, seed], p.len()));
        out.extend(idx.iter().map(|k| base + k));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(out))
}
