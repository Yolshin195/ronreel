//! Модели из библиотеки `assets/models/*.glb`: загрузка заранее и подгонка
//! под размер фигуры-заглушки. Наборы моделей бывают в разном масштабе
//! (сантиметры, «единица — клетка» и т.п.), поэтому модель вписывается
//! в коробку своей фигуры `shape` с сохранением пропорций и ставится на её низ.

use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use std::collections::HashSet;
use std::path::Path;

/// Какие модели есть в библиотеке, и заранее загруженные ручки на них,
/// чтобы предметы, появляющиеся посреди ролика, не опаздывали.
#[derive(Resource, Default)]
pub struct ModelLibrary {
    pub available: HashSet<String>,
    preload: Vec<Handle<WorldAsset>>,
}

impl ModelLibrary {
    /// Имена файлов `assets/models/*.glb` без расширения.
    pub fn scan(assets: &Path) -> Self {
        let available = std::fs::read_dir(assets.join("models"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (p.extension()? == "glb").then(|| p.file_stem()?.to_str().map(String::from))?
            })
            .collect();
        Self { available, preload: Vec::new() }
    }

    pub fn has(&self, name: &str) -> bool {
        self.available.contains(name)
    }

    /// Загружены ли все модели (для записи: не начинать, пока грузятся).
    pub fn loaded(&self, server: &AssetServer) -> bool {
        self.preload.iter().all(|h| server.is_loaded_with_dependencies(h))
    }
}

pub fn scene_path(model: &str) -> String {
    format!("models/{model}.glb")
}

fn load(server: &AssetServer, model: &str) -> Handle<WorldAsset> {
    server.load(GltfAssetLabel::Scene(0).from_asset(scene_path(model)))
}

/// Загрузить все модели библиотеки при старте.
pub fn preload(server: Res<AssetServer>, mut lib: ResMut<ModelLibrary>) {
    let mut names: Vec<_> = lib.available.iter().cloned().collect();
    names.sort();
    lib.preload = names.iter().map(|n| load(&server, n)).collect();
}

/// Модель ещё не подогнана под размер. Пока она скрыта.
#[derive(Component)]
pub struct FitTo {
    /// Полный размер коробки (у плоскости высота 0 — подгоняются X и Z).
    pub size: Vec3,
}

/// Модель под `parent`. С `fit` — вписывается в коробку `size`, центр
/// коробки в начале координат родителя.
pub fn spawn_model(commands: &mut Commands, server: &AssetServer, parent: Entity, model: &str, fit: Option<Vec3>) {
    let mut e = commands.spawn((WorldAssetRoot(load(server, model)), Transform::default(), ChildOf(parent)));
    if let Some(size) = fit {
        e.insert((FitTo { size }, Visibility::Hidden));
    }
}

/// Когда модель появилась в мире, считает её габариты и вписывает в коробку.
pub fn fit_models(
    mut commands: Commands,
    mut roots: Query<(Entity, &FitTo, &GlobalTransform, &mut Transform, &mut Visibility)>,
    children: Query<&Children>,
    meshes: Query<(&GlobalTransform, &Aabb)>,
) {
    for (e, fit, root_gt, mut tf, mut vis) in &mut roots {
        let to_local = root_gt.affine().inverse();
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        let mut found = false;
        for d in children.iter_descendants(e) {
            let Ok((gt, aabb)) = meshes.get(d) else { continue };
            found = true;
            let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
            for i in 0..8 {
                let corner = c + h * Vec3::new(
                    if i & 1 == 0 { -1.0 } else { 1.0 },
                    if i & 2 == 0 { -1.0 } else { 1.0 },
                    if i & 4 == 0 { -1.0 } else { 1.0 },
                );
                let p = to_local.transform_point3(gt.transform_point(corner));
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        if !found {
            continue;
        }
        let (scale, offset) = fit_box(lo, hi, fit.size);
        tf.scale = Vec3::splat(scale);
        tf.translation = offset;
        *vis = Visibility::Inherited;
        commands.entity(e).remove::<FitTo>();
    }
}

/// Масштаб и сдвиг, чтобы коробка модели `lo..hi` вписалась в коробку
/// `size` с центром в нуле: по центру X/Z, низом на низ.
pub fn fit_box(lo: Vec3, hi: Vec3, size: Vec3) -> (f32, Vec3) {
    let ext = (hi - lo).max(Vec3::splat(1e-4));
    let mut scale = f32::MAX;
    for k in 0..3 {
        if size[k] > 0.0 {
            scale = scale.min(size[k] / ext[k]);
        }
    }
    if scale == f32::MAX {
        scale = 1.0;
    }
    let bottom_center = Vec3::new((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0);
    (scale, Vec3::new(0.0, -size.y / 2.0, 0.0) - bottom_center * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_is_fitted_into_box_keeping_proportions() {
        // Модель 2×4×1 «в сантиметрах» с низом на y = 10, коробка 1×1×1.
        let (s, off) = fit_box(Vec3::new(-1.0, 10.0, 0.0), Vec3::new(1.0, 14.0, 1.0), Vec3::ONE);
        assert_eq!(s, 0.25); // по самой длинной стороне (высота 4 → 1)
        let lo = Vec3::new(-1.0, 10.0, 0.0) * s + off;
        let hi = Vec3::new(1.0, 14.0, 1.0) * s + off;
        assert!((lo.y + 0.5).abs() < 1e-5 && (hi.y - 0.5).abs() < 1e-5); // стоит на низу коробки
        assert!((lo.x + hi.x).abs() < 1e-5 && (lo.z + hi.z).abs() < 1e-5); // по центру
    }

    #[test]
    fn plane_fits_by_width_and_depth() {
        let (s, _) = fit_box(Vec3::new(-5.0, 0.0, -5.0), Vec3::new(5.0, 0.2, 5.0), Vec3::new(30.0, 0.0, 30.0));
        assert_eq!(s, 3.0);
    }
}

/// Отладка: `SCENE_DEBUG_HIDE=blend` прячет прозрачные материалы (стекло).
pub fn debug_hide(
    materials: Res<Assets<StandardMaterial>>,
    mut q: Query<(&MeshMaterial3d<StandardMaterial>, &mut Visibility)>,
) {
    let Ok(what) = std::env::var("SCENE_DEBUG_HIDE") else { return };
    for (m, mut v) in &mut q {
        if let Some(mat) = materials.get(&m.0) {
            let blend = matches!(mat.alpha_mode, AlphaMode::Blend);
            let unlit = mat.unlit;
            if (what.contains("blend") && blend) || (what.contains("unlit") && unlit) {
                *v = Visibility::Hidden;
            }
        }
    }
}

/// Стекло из моделей (прозрачные материалы) рисуется без освещения:
/// освещённое полупрозрачное стекло на фоне яркого неба давало чёрные
/// пятна (NaN в расчёте света на программном рендере). Без света стекло —
/// просто цветная полупрозрачная плёнка, в нарисованном стиле так и надо.
pub fn glass_unlit(mut materials: ResMut<Assets<StandardMaterial>>) {
    let ids: Vec<_> = materials
        .iter()
        .filter(|(_, m)| matches!(m.alpha_mode, AlphaMode::Blend) && !m.unlit)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = materials.get_mut(id) {
            m.unlit = true;
        }
    }
}
