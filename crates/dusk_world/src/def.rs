//! Описание мира в RON: `dusk.world.ron` (вид, список квадратов, дорога,
//! места) и `chunks/<i>_<j>.chunk.ron` (предметы и огни квадрата).

use bevy::asset::{io::Reader, AssetLoader, LoadContext};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// Цвет `"#RRGGBB"` (sRGB).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hex(pub String);

impl Hex {
    /// Линейный RGB; неразобранный цвет — ярко-розовый, чтобы бросался в глаза.
    pub fn linear(&self) -> Vec3 {
        match Srgba::hex(&self.0) {
            Ok(c) => {
                let l = LinearRgba::from(c);
                Vec3::new(l.red, l.green, l.blue)
            }
            Err(_) => Vec3::new(1.0, 0.0, 1.0),
        }
    }
}

/// Вид мира: небо, солнце, дымка. Углы — в градусах.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// Цвет неба по высоте: (0 — горизонт … 1 — зенит, цвет), до 8 точек.
    pub sky: Vec<(f32, Hex)>,
    /// Цвет земли в отражённом снизу свете.
    pub ground: Hex,
    /// Где видно солнце: вправо от -Z и над горизонтом.
    pub sun_azimuth: f32,
    pub sun_height: f32,
    /// Радиус диска.
    pub sun_size: f32,
    pub sun_glow: f32,
    /// Широкое и узкое сияние вокруг солнца.
    pub halo: (Hex, Hex),
    pub stars: f32,
    /// Дымка: в стороне от солнца, к солнцу, у самого солнца.
    pub haze: (Hex, Hex, Hex),
    pub haze_distance: f32,
    /// Насколько дымка гуще у земли и на какой высоте «земля».
    pub haze_mist: f32,
    pub haze_bottom: f32,
    /// Яркость окон и огня.
    pub glow: f32,
    pub fire: f32,
}

impl Style {
    /// Направление на солнце в осях Bevy.
    pub fn sun_dir(&self) -> Vec3 {
        let (a, e) = (self.sun_azimuth.to_radians(), self.sun_height.to_radians());
        Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
    }

    /// Цвет неба без диска солнца и звёзд — те же формулы, что в `common.wesl`.
    /// По нему считается рассеянный свет.
    pub fn sky_color(&self, d: Vec3) -> Vec3 {
        let stops: Vec<(f32, Vec3)> = self.sky.iter().map(|(p, c)| (*p, c.linear())).collect();
        let h = d.y.max(0.0);
        let mut c = stops.first().map(|s| s.1).unwrap_or(Vec3::ZERO);
        for w in stops.windows(2) {
            let k = ((h - w[0].0) / (w[1].0 - w[0].0).max(1e-5)).clamp(0.0, 1.0);
            c = c.lerp(w[1].1, k);
        }
        let s = d.dot(self.sun_dir()).max(0.0);
        c = c.lerp(self.halo.0.linear(), s.powi(14) * 0.55);
        c.lerp(self.halo.1.linear(), s.powi(140) * 0.85)
    }
}

/// Именованное место на карте.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub at: Vec3,
    pub yaw: f32,
}

/// Мир целиком.
#[derive(Asset, TypePath, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename = "World")]
pub struct WorldDef {
    /// Сторона квадрата, м.
    pub chunk: f32,
    pub style: Style,
    pub chunks: Vec<(i32, i32)>,
    pub places: BTreeMap<String, Place>,
    /// Середина полотна кольцевой дороги (последняя точка соединяется с первой).
    pub road: Vec<Vec3>,
    /// Просёлок: ломаная от кольца до дальней деревни.
    #[serde(default)]
    pub lane: Vec<Vec3>,
    /// Кто едет по кольцу: модель, доля круга в начале, скорость м/с (минус — навстречу).
    #[serde(default)]
    pub traffic: Vec<(String, f32, f32)>,
}

/// Предмет: модель, x, y, z, поворот (градусы), размер, оттенок (1 — как есть).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item(pub String, pub f32, pub f32, pub f32, pub f32, pub f32, pub f32);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fire {
    pub at: Vec3,
    pub size: f32,
    /// Сила света в ваттах Blender (в Bevy — ×1000 люмен).
    pub power: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lamp {
    pub at: Vec3,
    pub power: f32,
    pub color: (f32, f32, f32),
    pub range: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Smoke {
    pub at: Vec3,
    pub height: f32,
    pub width: f32,
}

/// Квадрат карты: что на нём стоит и светится.
#[derive(Asset, TypePath, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename = "Chunk")]
pub struct ChunkDef {
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub fires: Vec<Fire>,
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    #[serde(default)]
    pub smokes: Vec<Smoke>,
}

/// Загрузчик RON для двух типов файлов.
#[derive(TypePath)]
pub struct RonLoader<A: TypePath + Send + Sync + 'static> {
    ext: [&'static str; 1],
    _a: PhantomData<A>,
}

impl<A: TypePath + Send + Sync + 'static> RonLoader<A> {
    pub fn new(ext: &'static str) -> Self {
        Self { ext: [ext], _a: PhantomData }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RonError {
    #[error("файл не читается: {0}")]
    Io(#[from] std::io::Error),
    #[error("ошибка RON: {0}")]
    Ron(#[from] ron::error::SpannedError),
}

impl<A: Asset + for<'de> Deserialize<'de>> AssetLoader for RonLoader<A> {
    type Asset = A;
    type Settings = ();
    type Error = RonError;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<A, RonError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(ron::de::from_bytes(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &self.ext
    }
}
