//! Обводка контуров, как в мультфильме: «вывернутая оболочка». К каждому
//! мешу добавляется копия, раздутая вдоль сглаженных нормалей на ширину
//! обводки, тёмная и без освещения, у которой рисуется только внутренняя
//! сторона. Она видна лишь по краю силуэта и на изломах.
//!
//! Работает для фигур, моделей из библиотеки и персонажа со скелетом
//! (оболочка двигается теми же костями). Настройка — `look.outline`.

use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use std::collections::HashMap;

/// Ширина и материал обводки.
#[derive(Resource)]
pub struct Outline {
    pub width: f32,
    pub material: Option<Handle<StandardMaterial>>,
    pub color: Color,
}

/// Меш уже обведён (или обводка ему не нужна).
#[derive(Component)]
pub struct Outlined;

/// Сама оболочка-обводка.
#[derive(Component)]
pub struct OutlineHull;

/// Меньше этого (в метрах) не обводим: снежинки, огоньки, зрачки.
const MIN_SIZE: f32 = 0.09;

pub fn add_outlines(
    mut commands: Commands,
    mut outline: ResMut<Outline>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    q: Query<(Entity, &Mesh3d, &GlobalTransform, Option<&SkinnedMesh>), (Without<Outlined>, Without<OutlineHull>)>,
) {
    if outline.width <= 0.0 {
        return;
    }
    let color = outline.color;
    let material = outline
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                cull_mode: Some(Face::Front),
                ..default()
            })
        })
        .clone();
    for (e, mesh3d, gt, skinned) in &q {
        let Some(mesh) = meshes.get(&mesh3d.0) else { continue };
        // Размер меша в мире; у скелетного меша масштаб — у костей, берём как есть.
        let scale = if skinned.is_some() { 1.0 } else { gt.scale().abs().max_element().max(1e-4) };
        let Some(hull) = hull_mesh(mesh, outline.width / scale, MIN_SIZE / scale) else {
            commands.entity(e).insert(Outlined);
            continue;
        };
        let mut hull_entity = commands.spawn((
            Mesh3d(meshes.add(hull)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            OutlineHull,
            NotShadowCaster,
            ChildOf(e),
        ));
        if let Some(s) = skinned {
            hull_entity.insert(s.clone());
        }
        commands.entity(e).insert(Outlined);
    }
}

/// Оболочка меша: вершины сдвинуты на `width` вдоль нормали, усреднённой по
/// всем вершинам в той же точке (иначе у плоских граней на рёбрах будут
/// щели). `None` — меш слишком мелкий, плоский или без нормалей.
pub fn hull_mesh(mesh: &Mesh, width: f32, min_size: f32) -> Option<Mesh> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x3(nor)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
        return None;
    };
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for p in pos {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let ext = hi - lo;
    if ext.max_element() < min_size || ext.min_element() < 1e-3 {
        return None;
    }
    let key = |p: &[f32; 3]| [(p[0] * 1e4).round() as i64, (p[1] * 1e4).round() as i64, (p[2] * 1e4).round() as i64];
    // Разные нормали в каждой точке: одинаковые (от треугольников одной
    // грани) считаем один раз, чтобы они не перевешивали остальные грани угла.
    let mut normals: HashMap<[i64; 3], Vec<Vec3>> = HashMap::new();
    for (p, n) in pos.iter().zip(nor) {
        let n = Vec3::from(*n).normalize_or_zero();
        let list = normals.entry(key(p)).or_default();
        if !list.iter().any(|m| m.dot(n) > 0.999) {
            list.push(n);
        }
    }
    let dir: HashMap<[i64; 3], Vec3> = normals
        .into_iter()
        .map(|(k, list)| (k, list.iter().sum::<Vec3>().normalize_or_zero()))
        .collect();
    let moved: Vec<[f32; 3]> = pos.iter().map(|p| (Vec3::from(*p) + dir[&key(p)] * width).to_array()).collect();

    // Мелкие отдельные кусочки внутри одного меша (глаза, брови, губы у
    // персонажа) не обводим: ищем связные части и отбрасываем маленькие.
    let tri: Vec<u32> = match mesh.indices() {
        Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
        Some(Indices::U32(v)) => v.clone(),
        None => (0..pos.len() as u32).collect(),
    };
    let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
    let vid: Vec<usize> = pos.iter().map(|p| {
        let n = ids.len();
        *ids.entry(key(p)).or_insert(n)
    }).collect();
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for t in tri.chunks_exact(3) {
        let (a, b, c) = (vid[t[0] as usize], vid[t[1] as usize], vid[t[2] as usize]);
        let (ra, rb, rc) = (find(&mut parent, a), find(&mut parent, b), find(&mut parent, c));
        parent[rb] = ra;
        let rc = find(&mut parent, rc);
        let ra = find(&mut parent, ra);
        parent[rc] = ra;
    }
    let mut boxes: HashMap<usize, (Vec3, Vec3)> = HashMap::new();
    for (i, p) in pos.iter().enumerate() {
        let r = find(&mut parent, vid[i]);
        let b = boxes.entry(r).or_insert((Vec3::MAX, Vec3::MIN));
        b.0 = b.0.min(Vec3::from(*p));
        b.1 = b.1.max(Vec3::from(*p));
    }
    let keep: Vec<u32> = tri
        .chunks_exact(3)
        .filter(|t| {
            let r = find(&mut parent, vid[t[0] as usize]);
            let (lo, hi) = boxes[&r];
            (hi - lo).max_element() >= min_size
        })
        .flatten()
        .copied()
        .collect();
    if keep.is_empty() {
        return None;
    }

    let mut hull = Mesh::new(PrimitiveTopology::TriangleList, mesh.asset_usage);
    hull.insert_attribute(Mesh::ATTRIBUTE_POSITION, moved);
    hull.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor.clone());
    for attr in [Mesh::ATTRIBUTE_JOINT_INDEX, Mesh::ATTRIBUTE_JOINT_WEIGHT] {
        if let Some(v) = mesh.attribute(attr) {
            hull.insert_attribute(attr, v.clone());
        }
    }
    hull.insert_indices(Indices::U32(keep));
    Some(hull)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hull_of_a_cube_is_bigger_without_cracks() {
        let cube: Mesh = Cuboid::new(1.0, 1.0, 1.0).into();
        let hull = hull_mesh(&cube, 0.1, 0.05).expect("куб обводится");
        let Some(VertexAttributeValues::Float32x3(p)) = hull.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        // Все копии угла сдвинуты в одну и ту же точку — щелей нет.
        let corner: Vec<_> = p.iter().filter(|v| v[0] > 0.5 && v[1] > 0.5 && v[2] > 0.5).collect();
        assert!(!corner.is_empty());
        assert!(corner.windows(2).all(|w| (Vec3::from(*w[0]) - Vec3::from(*w[1])).length() < 1e-4));
        // Угол сдвинут по диагонали (1, 1, 1) на ширину обводки.
        let d = Vec3::from(*corner[0]) - Vec3::splat(0.5);
        assert!((d.length() - 0.1).abs() < 1e-3);
        assert!((d.normalize() - Vec3::ONE.normalize()).length() < 1e-3);
    }

    #[test]
    fn small_pieces_inside_a_mesh_are_not_outlined() {
        // Большой куб и крошечный кубик в одном меше: обводится только большой.
        let mut big: Mesh = Cuboid::new(1.0, 1.0, 1.0).into();
        let small: Mesh = Cuboid::new(0.02, 0.02, 0.02).mesh().build().translated_by(Vec3::X * 2.0);
        big.merge(&small).unwrap();
        let hull = hull_mesh(&big, 0.01, 0.09).unwrap();
        let Some(Indices::U32(i)) = hull.indices() else { panic!() };
        assert_eq!(i.len(), 36); // 12 треугольников большого куба
    }

    #[test]
    fn tiny_and_flat_meshes_are_skipped() {
        let tiny: Mesh = Sphere::new(0.02).mesh().ico(1).unwrap();
        assert!(hull_mesh(&tiny, 0.01, 0.09).is_none());
        let plane: Mesh = Plane3d::default().mesh().size(10.0, 10.0).into();
        assert!(hull_mesh(&plane, 0.01, 0.09).is_none());
    }
}
