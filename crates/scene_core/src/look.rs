//! «Студийный» вид кадра: палитра, тонмаппинг, цветокоррекция, bloom,
//! туман, глубина резкости, виньетка, мягкие тени, движение камеры.
//!
//! Всё включено по умолчанию. В файле сцены блок `look: (...)` меняет
//! отдельные настройки, `bloom: None` (и т.п.) выключает эффект.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::set::V3;

/// Цвет в файле сцены: `(r, g, b)` (sRGB 0..1), `"#RRGGBB"` или имя из
/// `look.palette`, например `"snow"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Paint {
    Rgb(f32, f32, f32),
    Name(String),
}

impl From<V3> for Paint {
    fn from((r, g, b): V3) -> Self {
        Paint::Rgb(r, g, b)
    }
}

impl Paint {
    /// Разбор `#RRGGBB` в sRGB 0..1.
    pub fn parse_hex(s: &str) -> Option<V3> {
        let h = s.strip_prefix('#')?;
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
        Some((c(0)?, c(2)?, c(4)?))
    }

    /// Цвет с подстановкой из палитры. `None` — имя не найдено или плохой `#hex`.
    pub fn resolve(&self, palette: &BTreeMap<String, Paint>) -> Option<V3> {
        match self {
            Paint::Rgb(r, g, b) => Some((*r, *g, *b)),
            Paint::Name(n) if n.starts_with('#') => Self::parse_hex(n),
            Paint::Name(n) => match palette.get(n)? {
                Paint::Name(inner) => Self::parse_hex(inner),
                Paint::Rgb(r, g, b) => Some((*r, *g, *b)),
            },
        }
    }

    /// Цвет после [`crate::SceneDef::apply_palette`]. Неразобранное имя
    /// рисуется ярко-розовым, чтобы ошибка была видна в кадре.
    pub fn rgb(&self) -> V3 {
        self.resolve(&BTreeMap::new()).unwrap_or((1.0, 0.0, 1.0))
    }
}

/// Тонмаппинг: как яркий HDR-кадр сжимается в обычные цвета.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tonemap {
    None,
    Reinhard,
    AcesFitted,
    AgX,
    #[default]
    TonyMcMapface,
    BlenderFilmic,
}

/// Цветокоррекция всего кадра.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Grading {
    /// Насыщенность, 1 — как есть.
    #[serde(default = "grading_saturation")]
    pub saturation: f32,
    /// Контраст, 1 — как есть.
    #[serde(default = "grading_contrast")]
    pub contrast: f32,
    /// Температура: плюс — теплее, минус — холоднее.
    #[serde(default)]
    pub temperature: f32,
}

fn grading_saturation() -> f32 { 1.08 }
fn grading_contrast() -> f32 { 1.06 }

impl Default for Grading {
    fn default() -> Self {
        Self { saturation: grading_saturation(), contrast: grading_contrast(), temperature: 0.0 }
    }
}

/// Свечение ярких мест (гирлянда, экраны, глаза куба).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BloomDef {
    #[serde(default = "bloom_intensity")]
    pub intensity: f32,
}

fn bloom_intensity() -> f32 { 0.22 }

/// Туман: дальние предметы растворяются в цвете фона.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FogDef {
    /// Цвет тумана; по умолчанию цвет фона сцены.
    #[serde(default)]
    pub color: Option<Paint>,
    /// С какого расстояния от камеры начинается туман (м).
    #[serde(default = "fog_start")]
    pub start: f32,
    /// Где туман становится сплошным (м).
    #[serde(default = "fog_end")]
    pub end: f32,
}

fn fog_start() -> f32 { 9.0 }
fn fog_end() -> f32 { 32.0 }

/// Глубина резкости: резко то, куда смотрит камера, фон мягко размыт.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DofDef {
    /// Диафрагма: меньше число — сильнее размытие (2 — сильно, 8 — едва).
    #[serde(default = "dof_aperture")]
    pub aperture: f32,
    /// Фокус в метрах от камеры; по умолчанию — на цель камеры.
    #[serde(default)]
    pub focus: Option<f32>,
}

fn dof_aperture() -> f32 { 2.8 }

/// Затемнение по краям кадра.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VignetteDef {
    /// 0 — нет, 1 — чёрные углы.
    #[serde(default = "vignette_intensity")]
    pub intensity: f32,
    /// Размер светлого центра.
    #[serde(default = "vignette_radius")]
    pub radius: f32,
}

fn vignette_intensity() -> f32 { 0.35 }
fn vignette_radius() -> f32 { 0.85 }

/// Небо: купол с плавным переходом от зенита к горизонту и светящимся
/// пятном солнца. Без неба фон — `background` сцены.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkyDef {
    /// Цвет в зените.
    pub top: Paint,
    /// Цвет у горизонта (с ним хорошо совпадает цвет тумана).
    pub horizon: Paint,
    /// Цвет ниже горизонта.
    #[serde(default)]
    pub ground: Option<Paint>,
    /// Солнце на небе.
    #[serde(default)]
    pub sun: Option<SkySun>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkySun {
    /// Направление на солнце (от сцены к солнцу).
    pub direction: crate::V3,
    pub color: Paint,
    /// Размер диска в градусах.
    #[serde(default = "sun_size")]
    pub size: f32,
    /// Яркость диска (больше 1 — светится через bloom).
    #[serde(default = "sun_glow")]
    pub glow: f32,
}

fn sun_size() -> f32 { 3.0 }
fn sun_glow() -> f32 { 6.0 }

/// Обводка контуров, как в мультфильме.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutlineDef {
    /// Толщина в метрах.
    #[serde(default = "outline_width")]
    pub width: f32,
    /// Цвет; по умолчанию тёмно-синий.
    #[serde(default)]
    pub color: Option<Paint>,
}

fn outline_width() -> f32 { 0.012 }

impl OutlineDef {
    /// Цвет обводки по умолчанию: не чёрный, а глубокий тёмно-синий — мягче.
    pub const DEFAULT_COLOR: V3 = (0.07, 0.08, 0.13);
}

/// Живая камера: медленный наезд и лёгкое «дыхание», как у оператора.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraMotion {
    /// Покачивание по горизонтали, градусы.
    #[serde(default = "camera_sway")]
    pub sway: f32,
    /// Наезд за весь ролик: доля расстояния до цели (0.05 — на 5% ближе).
    #[serde(default = "camera_push")]
    pub push: f32,
}

fn camera_sway() -> f32 { 0.8 }
fn camera_push() -> f32 { 0.06 }

impl Default for CameraMotion {
    fn default() -> Self {
        Self { sway: camera_sway(), push: camera_push() }
    }
}

/// Вид кадра.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Именованные цвета сцены: 5–6 штук держат кадр в одном стиле.
    #[serde(default)]
    pub palette: BTreeMap<String, Paint>,
    #[serde(default)]
    pub tonemapping: Tonemap,
    /// Экспозиция в стопах: плюс — светлее.
    #[serde(default)]
    pub exposure: f32,
    #[serde(default)]
    pub grading: Grading,
    #[serde(default = "default_bloom")]
    pub bloom: Option<BloomDef>,
    #[serde(default = "default_fog")]
    pub fog: Option<FogDef>,
    #[serde(default = "default_dof")]
    pub dof: Option<DofDef>,
    #[serde(default = "default_vignette")]
    pub vignette: Option<VignetteDef>,
    /// Затенение в углах и стыках (ambient occlusion).
    #[serde(default = "yes")]
    pub ao: bool,
    /// Мягкие края теней.
    #[serde(default = "yes")]
    pub soft_shadows: bool,
    #[serde(default = "default_camera")]
    pub camera: Option<CameraMotion>,
    #[serde(default = "default_outline")]
    pub outline: Option<OutlineDef>,
    /// Небо-купол. Нет — фон сцены однотонный.
    #[serde(default)]
    pub sky: Option<SkyDef>,
    /// Цвет рассеянного света (тени на закате — сиреневые, днём — голубоватые).
    #[serde(default)]
    pub ambient_color: Option<Paint>,
}

fn default_bloom() -> Option<BloomDef> { Some(BloomDef { intensity: bloom_intensity() }) }
fn default_fog() -> Option<FogDef> { Some(FogDef { color: None, start: fog_start(), end: fog_end() }) }
fn default_dof() -> Option<DofDef> { Some(DofDef { aperture: dof_aperture(), focus: None }) }
fn default_vignette() -> Option<VignetteDef> {
    Some(VignetteDef { intensity: vignette_intensity(), radius: vignette_radius() })
}
fn default_camera() -> Option<CameraMotion> { Some(CameraMotion::default()) }
fn default_outline() -> Option<OutlineDef> { Some(OutlineDef { width: outline_width(), color: None }) }
fn yes() -> bool { true }

impl Default for Look {
    fn default() -> Self {
        Self {
            palette: BTreeMap::new(),
            tonemapping: Tonemap::default(),
            exposure: 0.0,
            grading: Grading::default(),
            bloom: default_bloom(),
            fog: default_fog(),
            dof: default_dof(),
            vignette: default_vignette(),
            ao: true,
            soft_shadows: true,
            camera: default_camera(),
            outline: default_outline(),
            sky: None,
            ambient_color: None,
        }
    }
}

impl Look {
    /// Ошибки настроек.
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for (name, p) in &self.palette {
            if crate::set::is_valid_name(name) && !name.starts_with('#') {
                if p.resolve(&BTreeMap::new()).is_none() {
                    errors.push(format!("look.palette.{name}: нужен (r, g, b) или \"#RRGGBB\""));
                }
            } else {
                errors.push(format!("look.palette: имя «{name}» — только буквы, цифры, _ и -"));
            }
        }
        if let Some(f) = &self.fog {
            if !(f.start >= 0.0 && f.end > f.start) {
                errors.push("look.fog: нужно 0 <= start < end".into());
            }
        }
        if let Some(d) = &self.dof {
            if !(d.aperture > 0.0) || d.focus.is_some_and(|f| !(f > 0.0)) {
                errors.push("look.dof: aperture и focus должны быть > 0".into());
            }
        }
        if let Some(b) = &self.bloom {
            if !(b.intensity >= 0.0) {
                errors.push("look.bloom: intensity >= 0".into());
            }
        }
        if let Some(v) = &self.vignette {
            if !(0.0..=1.0).contains(&v.intensity) || !(v.radius > 0.0) {
                errors.push("look.vignette: intensity 0..1, radius > 0".into());
            }
        }
        if let Some(o) = &self.outline {
            if !(o.width > 0.0 && o.width < 0.2) {
                errors.push("look.outline: width от 0 до 0.2 м".into());
            }
        }
        if !(self.grading.saturation >= 0.0 && self.grading.contrast > 0.0) {
            errors.push("look.grading: saturation >= 0, contrast > 0".into());
        }
        errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> ron::Options {
        ron::Options::default().with_default_extension(
            ron::extensions::Extensions::IMPLICIT_SOME | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES,
        )
    }

    #[test]
    fn empty_look_is_full_studio() {
        let l: Look = opts().from_str("()").unwrap();
        assert_eq!(l, Look::default());
        assert!(l.bloom.is_some() && l.fog.is_some() && l.dof.is_some() && l.vignette.is_some());
        assert!(l.ao && l.soft_shadows && l.camera.is_some() && l.outline.is_some());
        assert!(l.validate().is_empty());
    }

    #[test]
    fn effects_can_be_tuned_and_turned_off() {
        let l: Look = opts()
            .from_str("(bloom: None, dof: (aperture: 5.6), fog: (start: 4.0, end: 20.0, color: \"#102030\"), camera: None, outline: (width: 0.02))")
            .unwrap();
        assert_eq!(l.bloom, None);
        assert_eq!(l.camera, None);
        assert_eq!(l.outline.as_ref().unwrap().width, 0.02);
        assert_eq!(l.dof.unwrap().aperture, 5.6);
        assert_eq!(l.fog.as_ref().unwrap().start, 4.0);
        assert!(l.vignette.is_some());
    }

    #[test]
    fn paint_accepts_tuple_hex_and_name() {
        let palette: BTreeMap<String, Paint> = opts()
            .from_str("{\"snow\": \"#FF8000\", \"ink\": (0.1, 0.2, 0.3)}")
            .unwrap();
        let p: Vec<Paint> = opts().from_str("[(1, 0.5, 0), \"#000000\", \"snow\", \"ink\", \"nope\"]").unwrap();
        let got: Vec<_> = p.iter().map(|p| p.resolve(&palette)).collect();
        assert_eq!(got[0], Some((1.0, 0.5, 0.0)));
        assert_eq!(got[1], Some((0.0, 0.0, 0.0)));
        assert_eq!(got[2], Some((1.0, 128.0 / 255.0, 0.0)));
        assert_eq!(got[3], Some((0.1, 0.2, 0.3)));
        assert_eq!(got[4], None);
        assert_eq!(Paint::parse_hex("#12345"), None);
    }

    #[test]
    fn bad_settings_are_errors() {
        let l: Look = opts()
            .from_str("(palette: {\"a\": \"red\"}, fog: (start: 10.0, end: 5.0), vignette: (intensity: 2.0))")
            .unwrap();
        assert_eq!(l.validate().len(), 3, "{:?}", l.validate());
    }
}
