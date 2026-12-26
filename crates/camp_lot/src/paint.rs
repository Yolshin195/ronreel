//! Рисованный вид: дома с листом материалов внутри glb (материалы `paint` и
//! `paint_metal`) и контуром тушью (`ink`). Пока так сделана только паровая
//! повозка, у остальных машин цвет в вершинах и общий материал карты.

use bevy::gltf::GltfMaterialName;
use bevy::image::{Image, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashSet;

pub struct PaintPlugin;

impl Plugin for PaintPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, prepare);
    }
}

/// Контур и стёкла не дают тени, листу нужны уменьшенные копии: без них
/// прожилки дерева издали рябят.
fn prepare(
    mut commands: Commands,
    new: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    materials: Option<Res<Assets<StandardMaterial>>>,
    images: Option<ResMut<Assets<Image>>>,
    mut done: Local<HashSet<AssetId<Image>>>,
) {
    let (Some(materials), Some(mut images)) = (materials, images) else { return };
    for (e, name, m) in &new {
        match name.0.as_str() {
            "ink" | "amber" | "shield" => {
                commands.entity(e).insert(NotShadowCaster);
            }
            "paint" | "paint_metal" => {
                let Some(sheet) = materials.get(&m.0).and_then(|m| m.base_color_texture.clone()) else { continue };
                if done.insert(sheet.id())
                    && let Some(mut i) = images.get_mut(&sheet)
                {
                    add_mips(&mut i);
                }
            }
            _ => {}
        }
    }
}

/// Все уменьшенные копии подряд за картинкой: каждая точка — среднее четырёх.
fn add_mips(image: &mut Image) {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let Some(data) = image.data.as_mut().filter(|d| d.len() == w * h * 4) else { return };
    let (mut from, mut w, mut h, mut levels) = (0, w, h, 1);
    while w > 8 && h > 8 {
        let (nw, nh) = (w / 2, h / 2);
        let to = data.len();
        data.resize(to + nw * nh * 4, 0);
        let (big, small) = data.split_at_mut(to);
        let big = &big[from..];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| big[((2 * y + dy) * w + 2 * x + dx) * 4 + c] as u32;
                    small[(y * nw + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        (from, w, h) = (to, nw, nh);
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
    let mut s = match &image.sampler {
        ImageSampler::Descriptor(d) => d.clone(),
        ImageSampler::Default => ImageSamplerDescriptor::linear(),
    };
    s.set_anisotropic_filter(8);
    image.sampler = ImageSampler::Descriptor(s);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn mips_go_one_after_another() {
        let size = Extent3d { width: 64, height: 64, depth_or_array_layers: 1 };
        let mut i = Image::new_fill(size, TextureDimension::D2, &[200, 100, 50, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        add_mips(&mut i);
        assert_eq!(i.texture_descriptor.mip_level_count, 4);
        let d = i.data.unwrap();
        assert_eq!(d.len(), 4 * (64 * 64 + 32 * 32 + 16 * 16 + 8 * 8));
        assert_eq!(&d[d.len() - 4..], &[200, 100, 50, 255]);
    }
}
