//! Описание декорации (сцены) в RON: объекты, актёры, свет, камера.
//!
//! Модели делаются один раз (Blender или скриптом) и лежат в
//! `assets/models/<имя>.glb`. Сцена собирается текстом из этой библиотеки.
//! Пока модели нет, рисуется фигура-заглушка из `shape`/`parts`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::look::Paint;
use crate::scenario::{Format, ValidationError};

/// (x, y, z) или (r, g, b).
pub type V3 = (f32, f32, f32);

/// Декорация: что стоит на площадке и кто на ней играет.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneDef {
    pub name: String,
    /// Цвет фона (sRGB 0..1).
    pub background: V3,
    /// Яркость рассеянного света.
    #[serde(default = "default_ambient")]
    pub ambient: f32,
    #[serde(default)]
    pub lights: Vec<Light>,
    /// Неподвижные объекты: пол, стол, стены.
    #[serde(default)]
    pub objects: Vec<Object>,
    /// Актёры по имени (то же имя, что в `actors` сценария).
    pub actors: BTreeMap<String, ActorDef>,
    pub camera: ByFormat<CameraDef>,
    /// Другие точки съёмки по имени («inside», «fire»…). Начальную можно
    /// выбрать переменной окружения SCENE_VIEW.
    #[serde(default)]
    pub views: BTreeMap<String, ByFormat<CameraDef>>,
    /// Разметка для ходьбы: где можно ходить, стены, места, точки.
    #[serde(default)]
    pub nav: Option<crate::nav::NavDef>,
    /// Готовый мир из `assets/worlds/<имя>` (карта, небо, дымка), поверх
    /// которого ставятся объекты и актёры сцены. Например, `"dusk"`.
    #[serde(default)]
    pub world: Option<String>,
    /// Вид кадра: палитра, свет, постобработка. Пустой — «студийный» по умолчанию.
    #[serde(default)]
    pub look: crate::look::Look,
}

fn default_ambient() -> f32 {
    400.0
}

/// Значение для вертикального и горизонтального кадра.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ByFormat<T> {
    pub vertical: T,
    pub landscape: T,
}

impl<T> ByFormat<T> {
    pub fn get(&self, format: Format) -> &T {
        if format.is_vertical() { &self.vertical } else { &self.landscape }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraDef {
    /// Куда смотрит камера.
    pub target: V3,
    /// Направление от цели к камере (нормализуется).
    pub direction: V3,
    pub distance: f32,
    /// Угол обзора по вертикали в градусах (по умолчанию 45).
    #[serde(default)]
    pub fov: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Light {
    Directional {
        illuminance: f32,
        from: V3,
        to: V3,
        #[serde(default)]
        shadows: bool,
        #[serde(default = "white_paint")]
        color: Paint,
    },
    Point {
        intensity: f32,
        position: V3,
        #[serde(default = "white_paint")]
        color: Paint,
        /// Дальность света, м.
        #[serde(default = "point_range")]
        range: f32,
    },
}

fn white_paint() -> Paint {
    Paint::Rgb(1.0, 1.0, 1.0)
}

fn point_range() -> f32 {
    20.0
}

/// Фигура-примитив.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Box { x: f32, y: f32, z: f32 },
    Sphere { radius: f32 },
    Capsule { radius: f32, length: f32 },
    Cylinder { radius: f32, height: f32 },
    /// Конус: основание внизу, вершина вверху, центр посередине высоты.
    Cone { radius: f32, height: f32 },
    Plane { width: f32, depth: f32 },
}

impl Shape {
    /// Половины размеров по X, Y, Z без поворота (у плоскости Y = 0).
    pub fn half_extents(&self) -> V3 {
        match *self {
            Shape::Box { x, y, z } => (x / 2.0, y / 2.0, z / 2.0),
            Shape::Sphere { radius } => (radius, radius, radius),
            Shape::Capsule { radius, length } => (radius, radius + length / 2.0, radius),
            Shape::Cylinder { radius, height } | Shape::Cone { radius, height } => (radius, height / 2.0, radius),
            Shape::Plane { width, depth } => (width / 2.0, 0.0, depth / 2.0),
        }
    }

    fn sizes(&self) -> Vec<f32> {
        match *self {
            Shape::Box { x, y, z } => vec![x, y, z],
            Shape::Sphere { radius } => vec![radius],
            Shape::Capsule { radius, length } => vec![radius, length],
            Shape::Cylinder { radius, height } => vec![radius, height],
            Shape::Cone { radius, height } => vec![radius, height],
            Shape::Plane { width, depth } => vec![width, depth],
        }
    }
}

/// Объект сцены или часть актёра.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    #[serde(default)]
    pub name: String,
    /// Модель из `assets/models/<model>.glb`. Если файла нет — рисуется `shape`.
    #[serde(default)]
    pub model: Option<String>,
    /// Заглушка (или единственный вид, если модели нет).
    pub shape: Shape,
    /// `(r, g, b)`, `"#RRGGBB"` или имя из `look.palette`.
    #[serde(default = "white_paint")]
    pub color: Paint,
    /// Свечение (линейный RGB, можно больше 1).
    #[serde(default)]
    pub emissive: Option<V3>,
    #[serde(default)]
    pub position: V3,
    /// Поворот в градусах вокруг X, Y, Z.
    #[serde(default)]
    pub rotation: V3,
    #[serde(default = "one")]
    pub scale: V3,
    /// Для части актёра со скелетом: сустав, к которому она крепится
    /// (`neck` — голова, `elbow_r` — правое предплечье и т.д.).
    #[serde(default)]
    pub attach: Option<String>,
    /// Подогнать модель под размер `shape`: модель любого масштаба
    /// уменьшается или увеличивается (с сохранением пропорций), чтобы
    /// поместиться в фигуру, и встаёт на её низ. `false` — как есть.
    #[serde(default = "yes")]
    pub fit: bool,
}

fn yes() -> bool {
    true
}

fn one() -> V3 {
    (1.0, 1.0, 1.0)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActorDef {
    /// Где актёр стоит в начале ролика.
    pub spawn: ByFormat<V3>,
    /// Высота над точкой актёра, где показывать реплику.
    #[serde(default = "default_bubble")]
    pub bubble_height: f32,
    /// Модель актёра. Если файла нет — рисуется `parts`.
    #[serde(default)]
    pub model: Option<String>,
    /// Части-примитивы (координаты относительно актёра или сустава из `attach`).
    #[serde(default)]
    pub parts: Vec<Object>,
    /// Скелет: `Humanoid(...)` — блочный человечек с суставами и жестами.
    #[serde(default)]
    pub rig: Option<crate::rig::Rig>,
    /// Куда смотрит, градусы вокруг вертикали: 0 — в камеру (+Z), 90 — в +X.
    #[serde(default)]
    pub yaw: f32,
    /// Поза в начале: стоит или сидит (на стуле, лавке, в кресле водителя).
    #[serde(default)]
    pub pose: crate::rig::Stance,
}

fn default_bubble() -> f32 {
    1.0
}

/// Имя модели, сцены и т.п. — простое имя файла без пути.
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// Путь к модели в библиотеке.
pub fn model_path(assets: &Path, model: &str) -> PathBuf {
    assets.join("models").join(format!("{model}.glb"))
}

/// Путь к файлу сцены.
pub fn scene_path(assets: &Path, scene: &str) -> PathBuf {
    assets.join("scenes").join(format!("{scene}.ron"))
}

impl SceneDef {
    /// Точка съёмки по имени; `None` или неизвестное имя — основная.
    pub fn view(&self, name: Option<&str>) -> &ByFormat<CameraDef> {
        name.and_then(|n| self.views.get(n)).unwrap_or(&self.camera)
    }

    pub fn from_ron(text: &str) -> Result<Self, ron::error::SpannedError> {
        ron::Options::default()
            .with_default_extension(
                ron::extensions::Extensions::IMPLICIT_SOME | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES,
            )
            .from_str(text)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("не удалось прочитать {}: {e}", path.display()))?;
        Self::from_ron(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Все цвета сцены: (где, цвет).
    fn paints_mut(&mut self) -> Vec<(String, &mut Paint)> {
        let mut out: Vec<(String, &mut Paint)> = Vec::new();
        for (i, o) in self.objects.iter_mut().enumerate() {
            out.push((format!("objects[{i}].color"), &mut o.color));
        }
        for (i, l) in self.lights.iter_mut().enumerate() {
            match l {
                Light::Directional { color, .. } | Light::Point { color, .. } => {
                    out.push((format!("lights[{i}].color"), color))
                }
            }
        }
        for (name, a) in self.actors.iter_mut() {
            for (i, o) in a.parts.iter_mut().enumerate() {
                out.push((format!("actors.{name}.parts[{i}].color"), &mut o.color));
            }
            if let Some(crate::rig::Rig::Humanoid(look)) = &mut a.rig {
                for (field, p) in look.paints_mut() {
                    out.push((format!("actors.{name}.rig.{field}"), p));
                }
            }
        }
        if let Some(c) = self.look.outline.as_mut().and_then(|o| o.color.as_mut()) {
            out.push(("look.outline.color".into(), c));
        }
        if let Some(fog) = self.look.fog.as_mut() {
            if let Some(c) = fog.color.as_mut() {
                out.push(("look.fog.color".into(), c));
            }
        }
        if let Some(sky) = self.look.sky.as_mut() {
            out.push(("look.sky.top".into(), &mut sky.top));
            out.push(("look.sky.horizon".into(), &mut sky.horizon));
            if let Some(g) = sky.ground.as_mut() {
                out.push(("look.sky.ground".into(), g));
            }
            if let Some(sun) = sky.sun.as_mut() {
                out.push(("look.sky.sun.color".into(), &mut sun.color));
            }
        }
        if let Some(c) = self.look.ambient_color.as_mut() {
            out.push(("look.ambient_color".into(), c));
        }
        out
    }

    /// Заменяет имена из палитры и `#hex` на `(r, g, b)`.
    /// Возвращает места, где цвет не разобран.
    pub fn apply_palette(&mut self) -> Vec<String> {
        let palette = self.look.palette.clone();
        let mut bad = Vec::new();
        for (at, p) in self.paints_mut() {
            match p.resolve(&palette) {
                Some(rgb) => *p = rgb.into(),
                None => bad.push(match p {
                    Paint::Name(n) => format!("{at}: цвет «{n}» — нет в look.palette и не #RRGGBB"),
                    Paint::Rgb(..) => format!("{at}: плохой цвет"),
                }),
            }
        }
        bad
    }

    /// Все объекты и части актёров с именем, где они описаны.
    fn all_objects(&self) -> impl Iterator<Item = (String, &Object)> {
        let objects = self.objects.iter().enumerate().map(|(i, o)| (format!("objects[{i}]"), o));
        let parts = self.actors.iter().flat_map(|(name, a)| {
            a.parts.iter().enumerate().map(move |(i, o)| (format!("actors.{name}.parts[{i}]"), o))
        });
        objects.chain(parts)
    }

    /// Ссылки на модели: (где, имя модели).
    pub fn model_refs(&self) -> Vec<(String, String)> {
        let mut refs: Vec<_> = self
            .all_objects()
            .filter_map(|(at, o)| o.model.clone().map(|m| (at, m)))
            .collect();
        for (name, a) in &self.actors {
            if let Some(m) = &a.model {
                refs.push((format!("actors.{name}"), m.clone()));
            }
        }
        refs
    }

    /// Модели, которых ещё нет в библиотеке (будут нарисованы заглушки).
    pub fn missing_models(&self, assets: &Path) -> Vec<String> {
        let mut missing: Vec<String> = self
            .model_refs()
            .into_iter()
            .map(|(_, m)| m)
            .filter(|m| is_valid_name(m) && !model_path(assets, m).exists())
            .collect();
        missing.sort();
        missing.dedup();
        missing
    }

    /// Ошибки описания: плохие имена моделей, неположительные размеры,
    /// актёр без модели и без частей, плохая камера.
    pub fn validate(&self) -> Vec<String> {
        let mut errors = self.look.validate();
        errors.extend(self.clone().apply_palette());
        if !is_valid_name(&self.name) {
            errors.push(format!("имя сцены «{}»: только буквы, цифры, _ и -", self.name));
        }
        for (at, m) in self.model_refs() {
            if !is_valid_name(&m) {
                errors.push(format!("{at}: модель «{m}» — нужно имя файла без пути и расширения"));
            }
        }
        for (at, o) in self.all_objects() {
            if o.shape.sizes().iter().any(|s| !(*s > 0.0)) {
                errors.push(format!("{at}: размеры фигуры должны быть > 0"));
            }
        }
        for (name, a) in &self.actors {
            if a.model.is_none() && a.parts.is_empty() && a.rig.is_none() {
                errors.push(format!("actors.{name}: нет ни model, ни parts, ни rig"));
            }
            for (i, part) in a.parts.iter().enumerate() {
                let Some(j) = &part.attach else { continue };
                if a.rig.is_none() {
                    errors.push(format!("actors.{name}.parts[{i}]: attach «{j}» есть только у актёра с rig"));
                } else if crate::rig::Joint::from_name(j).is_none() {
                    let names: Vec<_> = crate::rig::Joint::ALL.iter().map(|j| j.name()).collect();
                    errors.push(format!("actors.{name}.parts[{i}]: нет сустава «{j}» (есть: {})", names.join(", ")));
                }
            }
        }
        for (at, o) in self.objects.iter().enumerate() {
            if o.attach.is_some() {
                errors.push(format!("objects[{at}]: attach бывает только у частей актёра"));
            }
        }
        for (fmt, cam) in [("vertical", &self.camera.vertical), ("landscape", &self.camera.landscape)] {
            let (x, y, z) = cam.direction;
            if !(cam.distance > 0.0) || x * x + y * y + z * z == 0.0 {
                errors.push(format!("camera.{fmt}: distance > 0 и ненулевое direction"));
            }
        }
        errors
    }
}

impl crate::scenario::Scenario {
    /// Проверка сценария против сцены: все актёры сценария есть в сцене.
    pub fn validate_with_scene(&self, scene: &SceneDef) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        if self.in_valley() {
            return errors;
        }
        for actor in &self.actors {
            if !scene.actors.contains_key(actor) {
                errors.push(ValidationError {
                    step: 0,
                    message: format!("актёра «{actor}» нет в сцене «{}»", scene.name),
                });
            }
        }
        for (i, step) in self.steps.iter().enumerate() {
            if matches!(step.action, crate::scenario::Action::Gesture { .. }) {
                let rigged = scene.actors.get(&step.actor).is_some_and(|a| a.rig.is_some());
                if !rigged {
                    errors.push(ValidationError {
                        step: i,
                        message: format!("Gesture: у актёра «{}» нет скелета (rig) в сцене", step.actor),
                    });
                }
            }
        }
        errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::Scenario;

    const OFFICE: &str = include_str!("../../../assets/scenes/office.ron");

    fn minimal(extra_object: &str, actors: &str) -> String {
        format!(
            r#"SceneDef(
                name: "test",
                background: (0.0, 0.0, 0.0),
                objects: [{extra_object}],
                actors: {{ {actors} }},
                camera: (
                    vertical: (target: (0.0, 1.0, 0.0), direction: (0.0, 0.0, 1.0), distance: 5.0),
                    landscape: (target: (0.0, 1.0, 0.0), direction: (0.0, 0.0, 1.0), distance: 5.0),
                ),
            )"#
        )
    }

    const ACTOR_A: &str = r#""a": (spawn: (vertical: (0.0, 0.0, 0.0), landscape: (1.0, 0.0, 0.0)), parts: [(shape: Sphere(radius: 0.5))])"#;

    #[test]
    fn office_parses_and_is_valid() {
        let s = SceneDef::from_ron(OFFICE).expect("office.ron парсится");
        assert_eq!(s.name, "office");
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        assert!(s.actors.contains_key("aleksey") && s.actors.contains_key("cube"));
        assert!(!s.lights.is_empty());
    }

    #[test]
    fn new_year_scenario_matches_its_scene() {
        let scene = SceneDef::from_ron(include_str!("../../../assets/scenes/new_year.ron")).unwrap();
        let sc = Scenario::from_ron(include_str!("../../../assets/scenarios/new_year.ron")).unwrap();
        assert_eq!(sc.scene, "new_year");
        assert!(sc.validate_with_scene(&scene).is_empty());
    }

    #[test]
    fn spawn_depends_on_format() {
        let s = SceneDef::from_ron(&minimal("", ACTOR_A)).unwrap();
        let a = &s.actors["a"];
        assert_eq!(*a.spawn.get(Format::Vertical), (0.0, 0.0, 0.0));
        assert_eq!(*a.spawn.get(Format::Landscape), (1.0, 0.0, 0.0));
    }

    #[test]
    fn defaults_are_filled() {
        let s = SceneDef::from_ron(&minimal("(shape: Box(x: 1.0, y: 1.0, z: 1.0))", ACTOR_A)).unwrap();
        let o = &s.objects[0];
        assert_eq!(o.color, Paint::Rgb(1.0, 1.0, 1.0));
        assert_eq!(s.look, crate::look::Look::default());
        assert_eq!(o.scale, (1.0, 1.0, 1.0));
        assert_eq!(o.model, None);
        assert_eq!(s.ambient, 400.0);
        assert!(s.validate().is_empty());
    }

    #[test]
    fn bad_model_ref_is_an_error() {
        let obj = r#"(model: "../secret", shape: Box(x: 1.0, y: 1.0, z: 1.0))"#;
        let s = SceneDef::from_ron(&minimal(obj, ACTOR_A)).unwrap();
        let errors = s.validate();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("../secret"));
    }

    #[test]
    fn missing_model_falls_back_but_is_reported() {
        let obj = r#"(model: "desk", shape: Box(x: 1.0, y: 1.0, z: 1.0))"#;
        let s = SceneDef::from_ron(&minimal(obj, ACTOR_A)).unwrap();
        assert!(s.validate().is_empty());
        let dir = std::env::temp_dir().join("scene_core_missing_models_test");
        assert_eq!(s.missing_models(&dir), vec!["desk".to_string()]);
    }

    #[test]
    fn existing_model_is_not_missing() {
        let obj = r#"(model: "chair", shape: Box(x: 1.0, y: 1.0, z: 1.0))"#;
        let s = SceneDef::from_ron(&minimal(obj, ACTOR_A)).unwrap();
        let dir = std::env::temp_dir().join(format!("scene_core_models_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(model_path(&dir, "chair"), b"glb").unwrap();
        assert!(s.missing_models(&dir).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn zero_size_and_empty_actor_are_errors() {
        let obj = r#"(shape: Sphere(radius: 0.0))"#;
        let actor = r#""ghost": (spawn: (vertical: (0.0, 0.0, 0.0), landscape: (0.0, 0.0, 0.0)))"#;
        let errors = SceneDef::from_ron(&minimal(obj, actor)).unwrap().validate();
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    #[test]
    fn unknown_shape_is_a_parse_error() {
        let obj = r#"(shape: Torus(radius: 1.0))"#;
        assert!(SceneDef::from_ron(&minimal(obj, ACTOR_A)).is_err());
    }

    #[test]
    fn scenario_actor_missing_from_scene() {
        let scene = SceneDef::from_ron(&minimal("", ACTOR_A)).unwrap();
        let sc = Scenario::from_ron(r#"Scenario(title: "t", scene: "test", actors: ["a", "b"], steps: [])"#).unwrap();
        let errors = sc.validate_with_scene(&scene);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.contains("«b»"));
    }

    const RIGGED: &str = r#""a": (spawn: (vertical: (0.0, 0.0, 0.0), landscape: (0.0, 0.0, 0.0)), rig: Humanoid(shirt: (1.0, 0.0, 0.0)),
        parts: [(shape: Cone(radius: 0.2, height: 0.4), attach: "neck")])"#;

    #[test]
    fn rigged_actor_with_attached_part_is_valid() {
        let s = SceneDef::from_ron(&minimal("", RIGGED)).unwrap();
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        let crate::rig::Rig::Humanoid(look) = s.actors["a"].rig.clone().unwrap();
        assert_eq!(look.shirt, Paint::Rgb(1.0, 0.0, 0.0));
        assert_eq!(look.skin, crate::rig::HumanoidLook::default().skin);
    }

    #[test]
    fn bad_attach_is_an_error() {
        let bad_joint = RIGGED.replace("\"neck\"", "\"tail\"");
        assert_eq!(SceneDef::from_ron(&minimal("", &bad_joint)).unwrap().validate().len(), 1);
        let no_rig = r#""a": (spawn: (vertical: (0.0, 0.0, 0.0), landscape: (0.0, 0.0, 0.0)), parts: [(shape: Sphere(radius: 0.1), attach: "neck")])"#;
        assert_eq!(SceneDef::from_ron(&minimal("", no_rig)).unwrap().validate().len(), 1);
    }

    #[test]
    fn gesture_needs_rig() {
        let scene = SceneDef::from_ron(&minimal("", ACTOR_A)).unwrap();
        let sc = Scenario::from_ron(r#"Scenario(title: "t", scene: "test", actors: ["a"], steps: [(at: 0.0, actor: "a", action: Gesture(name: Nod))])"#).unwrap();
        assert_eq!(sc.validate_with_scene(&scene).len(), 1);
        let rigged = SceneDef::from_ron(&minimal("", RIGGED)).unwrap();
        assert!(sc.validate_with_scene(&rigged).is_empty());
    }

    #[test]
    fn palette_names_are_resolved_and_checked() {
        let obj = r##"(shape: Sphere(radius: 1.0), color: "snow"), (shape: Sphere(radius: 1.0), color: "#FF0000"), (shape: Sphere(radius: 1.0), color: "mud")"##;
        let text = minimal(obj, RIGGED).replace("objects:", r##"look: (palette: {"snow": (0.9, 0.95, 1.0), "red": "#C03030"}), objects:"##)
            .replace("shirt: (1.0, 0.0, 0.0)", "shirt: \"red\"");
        let mut s = SceneDef::from_ron(&text).unwrap();
        let errors = s.validate();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("mud"));
        assert_eq!(s.apply_palette().len(), 1);
        assert_eq!(s.objects[0].color, Paint::Rgb(0.9, 0.95, 1.0));
        assert_eq!(s.objects[1].color, Paint::Rgb(1.0, 0.0, 0.0));
        let crate::rig::Rig::Humanoid(look) = s.actors["a"].rig.clone().unwrap();
        assert_eq!(look.shirt.rgb(), (0xC0 as f32 / 255.0, 0x30 as f32 / 255.0, 0x30 as f32 / 255.0));
    }

    #[test]
    fn fit_is_on_by_default() {
        let s = SceneDef::from_ron(&minimal("(model: \"desk\", shape: Box(x: 1.0, y: 1.0, z: 1.0)), (shape: Box(x: 1.0, y: 1.0, z: 1.0), fit: false)", ACTOR_A)).unwrap();
        assert!(s.objects[0].fit);
        assert!(!s.objects[1].fit);
        assert_eq!(Shape::Capsule { radius: 0.5, length: 1.0 }.half_extents(), (0.5, 1.0, 0.5));
    }

    #[test]
    fn names_and_paths() {
        assert!(is_valid_name("office_2"));
        assert!(!is_valid_name("a/b"));
        assert!(!is_valid_name(""));
        assert_eq!(model_path(Path::new("assets"), "desk"), Path::new("assets/models/desk.glb"));
        assert_eq!(scene_path(Path::new("assets"), "office"), Path::new("assets/scenes/office.ron"));
    }
}
