use serde::{Deserialize, Serialize};

/// Актёры, которые есть в любой сцене и не перечисляются в `actors`.
pub const RESERVED_ACTORS: &[&str] = &["camera", "scene"];

/// Большая карта (`--walk`), где сценарий играют её жители.
pub const VALLEY: &str = "dusk";

/// Сценарий ролика: список шагов на шкале времени.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub title: String,
    /// Формат кадра. По умолчанию вертикальный 1080x1920 (Shorts/Reels).
    #[serde(default)]
    pub format: Format,
    /// Декорация из `assets/scenes/<scene>.ron`.
    #[serde(default = "default_scene")]
    pub scene: String,
    /// Обложка (превью) ролика. Без поля — кадр на 60% длины с названием ролика.
    #[serde(default)]
    pub cover: Option<Cover>,
    pub actors: Vec<String>,
    pub steps: Vec<Step>,
}

/// Обложка: кадр в момент `at` и крупная надпись поверх.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cover {
    pub at: f32,
    /// Надпись. Без поля — название ролика, `""` — без надписи.
    #[serde(default)]
    pub title: Option<String>,
}

fn default_scene() -> String {
    "office".into()
}

/// Формат кадра ролика.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Format {
    /// 9:16, 1080x1920 — Shorts, Reels, TikTok.
    #[default]
    Vertical,
    /// 16:9, 1920x1080 — обычное видео.
    Landscape,
    /// Любой размер в пикселях.
    Custom { width: u32, height: u32 },
}

impl Format {
    /// Размер кадра в пикселях (ширина, высота).
    pub fn resolution(self) -> (u32, u32) {
        match self {
            Format::Vertical => (1080, 1920),
            Format::Landscape => (1920, 1080),
            Format::Custom { width, height } => (width, height),
        }
    }

    /// Кадр выше, чем шире.
    pub fn is_vertical(self) -> bool {
        let (w, h) = self.resolution();
        h > w
    }
}

/// Один шаг: в момент `at` (секунды) актёр `actor` выполняет `action`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub at: f32,
    pub actor: String,
    pub action: Action,
}

/// Все действия, которые умеет сцена.
/// Новое действие = новый вариант здесь + обработчик в `scene_app`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Action {
    /// Реплика (субтитр). `duration` по умолчанию 3 секунды.
    Say {
        text: String,
        #[serde(default)]
        duration: Option<f32>,
    },
    /// Плавно переместить актёра в точку.
    MoveTo { x: f32, y: f32, z: f32, duration: f32 },
    /// Плавно приблизить/отдалить камеру до расстояния `distance`.
    Zoom { distance: f32, duration: f32 },
    /// Карточки идей вокруг Алексея.
    SpawnCards { titles: Vec<String> },
    /// Выбрать карточку (подсветить и вынести вперёд).
    PickCard { title: String },
    /// Сцена в сцене: внутри кадра начинает собираться та же сцена.
    ShowSceneInScene,
    /// Куча недоделанных идей: каждая — предмет с подписью, кучей на полу.
    /// `at` — центр кучи (без него — место по раскладке кадра).
    SpawnPile {
        items: Vec<crate::props::PileItem>,
        #[serde(default)]
        at: Option<(f32, f32, f32)>,
    },
    /// Сдвинуть всю кучу на (x, z), предметы кувыркаются, подписи гаснут.
    PushPile { x: f32, z: f32, duration: f32 },
    /// Новая идея: светящаяся карточка вылетает от актёра (обычно `cube`)
    /// и встаёт в центр кадра как выбранная.
    NewIdea { title: String },
    /// Жест актёра со скелетом: `Gesture(name: Wave)`. Без `duration` —
    /// длительность жеста по умолчанию. Во время `Say` человечек и так
    /// жестикулирует сам; `Gesture` нужен для заметного движения.
    Gesture {
        name: crate::rig::GestureKind,
        #[serde(default)]
        duration: Option<f32>,
    },
    /// Дойти до места по разметке карты: именованная точка, место (`nav.seats`),
    /// другой актёр или координаты `"x, z"`. Движок сам строит путь в обход
    /// стен и мебели (становится `Path`).
    WalkTo { to: String },
    /// Повернуться к актёру, точке или месту (становится `Face`).
    LookAt { target: String },
    /// Пройти по ломаной из точек (x, y, z) за `duration` секунд с ровной
    /// скоростью. Обычно путь строит движок по разметке карты (`nav`).
    Path { points: Vec<(f32, f32, f32)>, duration: f32 },
    /// Сесть на место из `nav.seats` сцены (актёр уже рядом).
    Sit { seat: String },
    /// Встать с места и отойти на точку подхода.
    Stand,
    /// Сесть за руль ближайшего дома на колёсах и доехать по дороге до места.
    /// Есть только на большой карте (сцена с `world`).
    Drive { to: String },
    /// Повернуться: градусы вокруг вертикали, 0 — в камеру (+Z), 90 — в +X.
    Face { yaw: f32 },
    /// Настроение: Neutral, Happy, Sad, Thinking, Surprised, Angry.
    Mood { mood: crate::rig::Mood },
    /// Камера (актёр `camera`): переключиться на точку съёмки из `views`.
    Cut { view: String },
    /// Камера: плавно перейти к новому кадру.
    Shot {
        target: (f32, f32, f32),
        direction: (f32, f32, f32),
        distance: f32,
        #[serde(default)]
        fov: Option<f32>,
        duration: f32,
    },
    /// Камера: следить за актёром со спины (`None` — перестать).
    Follow {
        #[serde(default)]
        actor: Option<String>,
    },
    /// Камера внутри мира, которая снимает ролик (живой режим): взять,
    /// поставить, навести, начать и закончить запись. См. `camcorder`.
    Camcorder { op: crate::camcorder::CamOp },
}

impl Action {
    /// Длительность действия. `0.0` = мгновенное.
    pub fn duration(&self) -> f32 {
        match self {
            Action::Say { duration, .. } => duration.unwrap_or(Self::DEFAULT_SAY_SECONDS),
            Action::MoveTo { duration, .. } | Action::Zoom { duration, .. } => *duration,
            Action::SpawnCards { .. } | Action::PickCard { .. } | Action::ShowSceneInScene => 0.0,
            Action::Gesture { name, duration } => duration.unwrap_or(name.default_duration()),
            Action::SpawnPile { .. } | Action::NewIdea { .. } => 0.0,
            Action::PushPile { duration, .. } => *duration,
            Action::Path { duration, .. } | Action::Shot { duration, .. } => *duration,
            Action::Sit { .. } | Action::Stand => Self::SEAT_SECONDS,
            Action::Face { .. } | Action::Mood { .. } | Action::Cut { .. } | Action::Follow { .. } => 0.0,
            Action::Camcorder { .. } => 0.0,
            Action::WalkTo { .. } | Action::LookAt { .. } | Action::Drive { .. } => 0.0,
        }
    }

    pub const DEFAULT_SAY_SECONDS: f32 = 3.0;
    /// Сколько длится «сесть» и «встать».
    pub const SEAT_SECONDS: f32 = 0.7;

    /// Короткое имя для логов.
    pub fn name(&self) -> &'static str {
        match self {
            Action::Say { .. } => "Say",
            Action::MoveTo { .. } => "MoveTo",
            Action::Zoom { .. } => "Zoom",
            Action::SpawnCards { .. } => "SpawnCards",
            Action::PickCard { .. } => "PickCard",
            Action::ShowSceneInScene => "ShowSceneInScene",
            Action::Gesture { .. } => "Gesture",
            Action::SpawnPile { .. } => "SpawnPile",
            Action::PushPile { .. } => "PushPile",
            Action::NewIdea { .. } => "NewIdea",
            Action::Path { .. } => "Path",
            Action::WalkTo { .. } => "WalkTo",
            Action::LookAt { .. } => "LookAt",
            Action::Sit { .. } => "Sit",
            Action::Stand => "Stand",
            Action::Drive { .. } => "Drive",
            Action::Face { .. } => "Face",
            Action::Mood { .. } => "Mood",
            Action::Cut { .. } => "Cut",
            Action::Shot { .. } => "Shot",
            Action::Follow { .. } => "Follow",
            Action::Camcorder { .. } => "Camcorder",
        }
    }
}

impl Step {
    /// Момент окончания шага (для мгновенных совпадает с `at`).
    pub fn end(&self) -> f32 {
        self.at + self.action.duration()
    }
}

/// Ошибка проверки сценария (сам RON при этом прочитался).
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationError {
    pub step: usize,
    pub message: String,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "шаг {}: {}", self.step, self.message)
    }
}

impl Scenario {
    /// Прочитать сценарий из строки RON.
    /// Включено `implicit_some`: можно писать `duration: 5.0` вместо `Some(5.0)`.
    pub fn from_ron(text: &str) -> Result<Self, ron::error::SpannedError> {
        ron::Options::default()
            .with_default_extension(
                ron::extensions::Extensions::IMPLICIT_SOME | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES,
            )
            .from_str(text)
    }

    /// Прочитать сценарий из файла.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("не удалось прочитать {}: {e}", path.display()))?;
        Self::from_ron(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Записать сценарий обратно в RON (удобно для генерации).
    pub fn to_ron(&self) -> String {
        ron::ser::to_string_pretty(
            self,
            ron::ser::PrettyConfig::default().extensions(
                ron::extensions::Extensions::IMPLICIT_SOME | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES,
            ),
        )
            .expect("сценарий всегда сериализуется")
    }

    /// Проверки, которые не ловит сам формат: неизвестные актёры,
    /// отрицательное время, неположительная длительность.
    pub fn validate(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        let (w, h) = self.format.resolution();
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            errors.push(ValidationError {
                step: 0,
                message: format!("размер кадра {w}x{h} вне 1..8192"),
            });
        }
        if !crate::set::is_valid_name(&self.scene) {
            errors.push(ValidationError {
                step: 0,
                message: format!("scene «{}»: нужно имя файла без пути", self.scene),
            });
        }
        if let Some(c) = &self.cover {
            if !(c.at >= 0.0 && c.at <= self.length()) {
                errors.push(ValidationError {
                    step: 0,
                    message: format!("cover.at = {} должен быть в пределах ролика 0..{}", c.at, self.length()),
                });
            }
        }
        for (i, step) in self.steps.iter().enumerate() {
            let known = self.actors.iter().any(|a| a == &step.actor)
                || RESERVED_ACTORS.contains(&step.actor.as_str());
            if !known {
                errors.push(ValidationError {
                    step: i,
                    message: format!("неизвестный актёр «{}»", step.actor),
                });
            }
            if !(step.at >= 0.0) {
                errors.push(ValidationError {
                    step: i,
                    message: format!("время at = {} должно быть >= 0", step.at),
                });
            }
            let long = matches!(
                step.action,
                Action::MoveTo { .. } | Action::Zoom { .. } | Action::PushPile { .. } | Action::Path { .. } | Action::Shot { .. }
            )
                || matches!(step.action, Action::Say { duration: Some(_), .. })
                || matches!(step.action, Action::Gesture { duration: Some(_), .. });
            if long && !(step.action.duration() > 0.0) {
                errors.push(ValidationError {
                    step: i,
                    message: format!("{}: duration должна быть > 0", step.action.name()),
                });
            }
        }
        errors
    }

    /// Играют живые персонажи большой карты: они сами ищут дорогу и знают
    /// места по именам, поэтому разметка и актёры сцены не нужны.
    pub fn in_valley(&self) -> bool {
        self.scene == VALLEY && !self.actors.is_empty()
    }

    /// Момент кадра для обложки.
    pub fn cover_time(&self) -> f32 {
        match &self.cover {
            Some(c) => c.at,
            None => self.length() * 0.6,
        }
    }

    /// Надпись на обложке (`None` — без надписи).
    pub fn cover_title(&self) -> Option<&str> {
        let t = match &self.cover {
            Some(Cover { title: Some(t), .. }) => t.as_str(),
            _ => self.title.as_str(),
        };
        (!t.is_empty()).then_some(t)
    }

    /// Длина ролика: конец самого позднего шага.
    pub fn length(&self) -> f32 {
        self.steps.iter().map(Step::end).fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW_YEAR: &str = include_str!("../../../assets/scenarios/new_year.ron");

    #[test]
    fn parses_new_year_scenario() {
        let s = Scenario::from_ron(NEW_YEAR).expect("new_year.ron парсится");
        assert_eq!(s.actors, vec!["aleksey", "cube"]);
        assert!(s.steps.len() >= 7);
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        assert!(s.steps.iter().any(|st| matches!(st.action, Action::Say { .. })));
        assert!(s.steps.iter().any(|st| matches!(st.action, Action::SpawnPile { .. })));
        assert!(s.steps.iter().any(|st| matches!(st.action, Action::NewIdea { .. })));
    }

    #[test]
    fn cover_defaults_and_overrides() {
        let base = |cover: &str| {
            Scenario::from_ron(&format!(
                r#"Scenario(title: "Ролик", {cover} actors: ["a"], steps: [
                    (at: 0.0, actor: "a", action: MoveTo(x: 0.0, y: 0.0, z: 0.0, duration: 10.0)),
                ])"#
            ))
            .unwrap()
        };
        let d = base("");
        assert_eq!(d.cover_time(), 6.0);
        assert_eq!(d.cover_title(), Some("Ролик"));
        let c = base(r#"cover: (at: 2.5, title: "Смотри!"),"#);
        assert_eq!(c.cover_time(), 2.5);
        assert_eq!(c.cover_title(), Some("Смотри!"));
        assert_eq!(base(r#"cover: (at: 1.0),"#).cover_title(), Some("Ролик"));
        assert_eq!(base(r#"cover: (at: 1.0, title: ""),"#).cover_title(), None);
        assert!(c.validate().is_empty());
        assert_eq!(base(r#"cover: (at: 99.0),"#).validate().len(), 1);
    }

    #[test]
    fn new_year_scenario_is_vertical() {
        let s = Scenario::from_ron(NEW_YEAR).unwrap();
        assert_eq!(s.format, Format::Vertical);
        assert_eq!(s.format.resolution(), (1080, 1920));
    }

    #[test]
    fn format_defaults_to_vertical_and_parses_all_variants() {
        let base = |fmt: &str| {
            Scenario::from_ron(&format!(r#"Scenario(title: "t", {fmt} actors: [], steps: [])"#)).unwrap()
        };
        assert_eq!(base("").format, Format::Vertical);
        assert_eq!(base("format: Landscape,").format.resolution(), (1920, 1080));
        assert!(!base("format: Landscape,").format.is_vertical());
        let custom = base("format: Custom(width: 720, height: 1280),").format;
        assert_eq!(custom.resolution(), (720, 1280));
        assert!(custom.is_vertical());
    }

    #[test]
    fn all_example_scenarios_parse() {
        for text in [
            NEW_YEAR,
            include_str!("../../../assets/scenarios/camper_workday.ron"),
            include_str!("../../../assets/scenarios/camper_preview.ron"),
            include_str!("../../../assets/scenarios/valley_evening.ron"),
            include_str!("../../../assets/scenarios/valley_ride.ron"),
        ] {
            let s = Scenario::from_ron(text).unwrap();
            assert!(s.validate().is_empty(), "{:?}", s.validate());
        }
    }

    #[test]
    fn validate_rejects_zero_size_frame() {
        let s = Scenario::from_ron(
            r#"Scenario(title: "t", format: Custom(width: 0, height: 1920), actors: [], steps: [])"#,
        )
        .unwrap();
        assert_eq!(s.validate().len(), 1);
    }

    #[test]
    fn parses_every_action_variant() {
        let text = r#"Scenario(
            title: "все действия",
            actors: ["a"],
            steps: [
                (at: 0.0, actor: "a", action: Say(text: "привет")),
                (at: 0.5, actor: "a", action: Say(text: "долго", duration: 5.0)),
                (at: 1.0, actor: "a", action: MoveTo(x: 1.0, y: 2.0, z: 3.0, duration: 1.5)),
                (at: 2.0, actor: "camera", action: Zoom(distance: 8.0, duration: 2.0)),
                (at: 3.0, actor: "scene", action: SpawnCards(titles: ["x", "y"])),
                (at: 4.0, actor: "a", action: PickCard(title: "x")),
                (at: 5.0, actor: "scene", action: ShowSceneInScene),
            ],
        )"#;
        let s = Scenario::from_ron(text).unwrap();
        assert_eq!(s.steps.len(), 7);
        assert_eq!(s.steps[0].action.duration(), Action::DEFAULT_SAY_SECONDS);
        assert_eq!(s.steps[1].action.duration(), 5.0);
        assert_eq!(
            s.steps[2].action,
            Action::MoveTo { x: 1.0, y: 2.0, z: 3.0, duration: 1.5 }
        );
        assert_eq!(s.steps[4].action.duration(), 0.0);
        assert_eq!(s.steps[6].action, Action::ShowSceneInScene);
        assert!(s.validate().is_empty());
    }

    #[test]
    fn gesture_parses_with_default_duration() {
        let s = Scenario::from_ron(
            r#"Scenario(title: "t", actors: ["a"], steps: [
                (at: 0.0, actor: "a", action: Gesture(name: Wave)),
                (at: 2.0, actor: "a", action: Gesture(name: Shrug, duration: 3.0)),
            ])"#,
        )
        .unwrap();
        assert_eq!(s.steps[0].action.duration(), crate::rig::GestureKind::Wave.default_duration());
        assert_eq!(s.steps[1].action.duration(), 3.0);
        assert!(s.validate().is_empty());
    }

    #[test]
    fn pile_actions_parse() {
        let s = Scenario::from_ron(
            r#"Scenario(title: "t", actors: ["a"], steps: [
                (at: 1.0, actor: "scene", action: SpawnPile(items: [
                    (title: "Бухгалтерия", prop: Calculator),
                    (title: "Призрак", prop: Ghost),
                ])),
                (at: 2.0, actor: "scene", action: SpawnPile(items: [(title: "x", prop: Crate)], at: (1.0, 0.0, -1.0))),
                (at: 3.0, actor: "scene", action: PushPile(x: -3.0, z: -1.0, duration: 1.0)),
                (at: 4.0, actor: "a", action: NewIdea(title: "Генератор сцен")),
            ])"#,
        )
        .unwrap();
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        assert_eq!(s.steps[2].action.duration(), 1.0);
        assert_eq!(s.steps[3].action.duration(), 0.0);
        let Action::SpawnPile { items, at } = &s.steps[0].action else { panic!() };
        assert_eq!(items[1].prop, crate::props::PropKind::Ghost);
        assert_eq!(*at, None);
        let bad = Scenario::from_ron(r#"Scenario(title: "t", actors: [], steps: [(at: 0.0, actor: "scene", action: PushPile(x: 1.0, z: 0.0, duration: 0.0))])"#).unwrap();
        assert_eq!(bad.validate().len(), 1);
    }

    #[test]
    fn unknown_action_is_a_parse_error() {
        let text = r#"Scenario(title: "t", actors: [], steps: [
            (at: 0.0, actor: "scene", action: Dance(speed: 1.0)),
        ])"#;
        let err = Scenario::from_ron(text).unwrap_err();
        assert!(err.to_string().contains("Dance"), "{err}");
    }

    #[test]
    fn missing_field_is_a_parse_error() {
        let text = r#"Scenario(title: "t", actors: ["a"], steps: [
            (at: 0.0, actor: "a", action: MoveTo(x: 1.0, y: 1.0, z: 1.0)),
        ])"#;
        assert!(Scenario::from_ron(text).is_err());
    }

    #[test]
    fn validate_finds_unknown_actor_and_bad_numbers() {
        let text = r#"Scenario(title: "t", actors: ["a"], steps: [
            (at: -1.0, actor: "ghost", action: Zoom(distance: 3.0, duration: 0.0)),
        ])"#;
        let s = Scenario::from_ron(text).unwrap();
        let errors = s.validate();
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].message.contains("ghost"));
    }

    #[test]
    fn round_trip_through_ron() {
        let s = Scenario::from_ron(NEW_YEAR).unwrap();
        let again = Scenario::from_ron(&s.to_ron()).unwrap();
        assert_eq!(s, again);
    }

    #[test]
    fn length_is_latest_end() {
        let text = r#"Scenario(title: "t", actors: ["a"], steps: [
            (at: 1.0, actor: "a", action: MoveTo(x: 0.0, y: 0.0, z: 0.0, duration: 4.0)),
            (at: 3.0, actor: "scene", action: ShowSceneInScene),
        ])"#;
        assert_eq!(Scenario::from_ron(text).unwrap().length(), 5.0);
    }
}
