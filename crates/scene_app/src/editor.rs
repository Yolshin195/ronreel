//! Панель сценариев в окне игры (живой режим, `--play`).
//!
//! Слева — список сценариев RON (`assets/scenarios`) и скриптов Rhai
//! (`assets/scripts`). Файл открывается в редакторе кода прямо в окне;
//! можно создать новый, сохранить в assets и нажать «Играть»:
//!
//! * RON — сцена возвращается в начальное положение и сценарий играет с
//!   начала (время шагов отсчитывается от нажатия). Шаги раскладывает тот же
//!   режиссёр, что у MCP и видео, поэтому то, что сыграло здесь, так же
//!   запишется в ролик.
//! * Rhai — скрипт идёт с текущего положения, как через MCP `run_script`.
//!
//! «Стоп» останавливает скрипты и снимает ещё не начатые шаги, «Заново» —
//! сцена в начало и тот же текст снова. Ошибки разбора и скриптов — внизу
//! панели. Вид кадра: 16:9 (игра, можно на весь экран) или 9:16 (шортс).
//!
//! Клавиши (когда не печатаешь в панели): Tab — показать/скрыть панель,
//! V — 16:9 или 9:16, F11 — полный экран. В редакторе: Ctrl+S — сохранить,
//! Ctrl+Enter — играть.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};
use bevy_egui::{egui, EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};
use scene_core::director::Director;
use scene_core::{Format, Scenario, SceneDef, Timeline};
use serde_json::Value;

use crate::actions::{PathTween, SeatTween, ShotTween, Spawned, StepTween, Tween, ZoomTween};
use crate::frame::{FrameAspect, ViewArea};
use crate::humanoid::{ActorMood, Stance};
use crate::live::{Live, Request};
use crate::player::Player;
use crate::scene::{self, Actor, CameraRig, InitialTransform, SceneAssets, SceneSpec};
use crate::script::Scripts;

/// Ширина панели при старте (логические px).
pub const PANEL_WIDTH: f32 = 430.0;

/// Связь панели с ядром: тот же канал команд и те же скрипты, что у MCP.
#[derive(Resource, Clone)]
pub struct LiveLink {
    pub tx: Sender<Request>,
    pub scripts: Scripts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Ron,
    Rhai,
}

impl Kind {
    fn dir(self) -> &'static str {
        match self {
            Kind::Ron => "scenarios",
            Kind::Rhai => "scripts",
        }
    }
    fn ext(self) -> &'static str {
        match self {
            Kind::Ron => "ron",
            Kind::Rhai => "rhai",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Entry {
    kind: Kind,
    name: String,
}

/// Что нажали в панели; делается в обычной системе, где доступна сцена.
#[derive(Clone, PartialEq, Debug)]
enum Do {
    Play,
    Stop,
    Restart,
    Format(Format),
    Fullscreen,
    /// Перезапустить игру на этой карте.
    OpenMap(String),
    /// Записать открытый сценарий RON в видео.
    Record,
}

#[derive(Resource)]
pub struct Editor {
    assets: PathBuf,
    /// Сцена, открытая в окне (`--play camper`).
    scene: String,
    pub open: bool,
    files: Vec<Entry>,
    kind: Kind,
    /// Имя файла без расширения.
    name: String,
    /// Файл уже есть на диске под этим именем (иначе — новый).
    on_disk: bool,
    text: String,
    saved: String,
    /// Сообщения внизу панели: (ошибка?, текст).
    log: Vec<(bool, String)>,
    /// Скрипт, запущенный из панели.
    run: Option<u64>,
    queue: Vec<Do>,
    /// Повторный щелчок по другому файлу при несохранённых правках.
    confirm: Option<Entry>,
    /// Для проверок без мыши: SCENE_EDITOR_PLAY=секунды — нажать «Играть».
    autoplay: Option<f32>,
    /// Что играет сейчас (для подсветки строки).
    played: Option<Played>,
    /// Строки редактора, которые сейчас исполняются (с нуля).
    highlight: Vec<usize>,
    /// Карты из assets/scenes.
    maps: Vec<String>,
    /// Карта сценария RON (для подписи в списке), по имени файла.
    ron_maps: std::collections::HashMap<String, String>,
    /// Сценарий просит другую карту — показать кнопку «Открыть карту».
    need_map: Option<String>,
    /// Повторный щелчок по карте при несохранённых правках.
    confirm_map: Option<String>,
    /// Что передать при перезапуске как было (`--port N`, `--no-mcp`).
    pub keep_args: Vec<String>,
    /// Идёт запись ролика.
    recording: Option<crate::launch::Recording>,
}

/// Текст, который нажали «Играть», и где в нём шаги.
struct Played {
    text: String,
    /// Время сцены при нажатии.
    start: f32,
    /// RON: (начало, конец, строка) каждого шага сценария. У Rhai пусто —
    /// строку сообщает сам скрипт.
    steps: Vec<(f32, f32, usize)>,
}

impl Editor {
    pub fn new(assets: PathBuf, scene: String, edit: Option<String>) -> Self {
        let mut ed = Self {
            assets,
            scene,
            open: true,
            files: vec![],
            kind: Kind::Rhai,
            name: String::new(),
            on_disk: false,
            text: String::new(),
            saved: String::new(),
            log: vec![],
            run: None,
            queue: vec![],
            confirm: None,
            autoplay: std::env::var("SCENE_EDITOR_PLAY").ok().and_then(|s| s.parse().ok()),
            played: None,
            highlight: vec![],
            maps: vec![],
            ron_maps: Default::default(),
            need_map: None,
            confirm_map: None,
            keep_args: vec![],
            recording: None,
        };
        ed.rescan();
        if let Some(path) = edit {
            ed.open_path(&path);
        } else if let Some(first) = ed.files.iter().find(|f| f.kind == Kind::Rhai).cloned() {
            ed.open_entry(&first);
        }
        ed
    }

    fn path(&self, kind: Kind, name: &str) -> PathBuf {
        self.assets.join(kind.dir()).join(format!("{name}.{}", kind.ext()))
    }

    fn rescan(&mut self) {
        let mut files = vec![];
        for kind in [Kind::Ron, Kind::Rhai] {
            let Ok(rd) = std::fs::read_dir(self.assets.join(kind.dir())) else { continue };
            let mut names: Vec<String> = rd
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    (p.extension()?.to_str()? == kind.ext()).then(|| p.file_stem()?.to_str().map(String::from))?
                })
                .collect();
            names.sort();
            files.extend(names.into_iter().map(|name| Entry { kind, name }));
        }
        self.ron_maps = files
            .iter()
            .filter(|f| f.kind == Kind::Ron)
            .filter_map(|f| {
                let text = std::fs::read_to_string(self.path(Kind::Ron, &f.name)).ok()?;
                Some((f.name.clone(), Scenario::from_ron(&text).ok()?.scene))
            })
            .collect();
        self.files = files;
        self.maps = crate::launch::scenes(&self.assets);
    }

    /// Открытый файл на диске (для `--edit` при перезапуске).
    fn current_path(&self) -> Option<PathBuf> {
        self.on_disk.then(|| self.path(self.kind, &self.name))
    }

    /// `--edit scripts/evening.rhai`, `assets/scenarios/x.ron` или полный путь.
    fn open_path(&mut self, path: &str) {
        let p = std::path::Path::new(path);
        let kind = match p.extension().and_then(|e| e.to_str()) {
            Some("ron") => Kind::Ron,
            Some("rhai") => Kind::Rhai,
            _ => {
                self.error(format!("{path}: нужен файл .ron или .rhai"));
                return;
            }
        };
        let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("new").to_string();
        let full = if p.is_file() { p.to_path_buf() } else { self.path(kind, &name) };
        match std::fs::read_to_string(&full) {
            Ok(text) => self.load(kind, name, text, true),
            Err(e) => self.error(format!("{}: {e}", full.display())),
        }
    }

    fn open_entry(&mut self, e: &Entry) {
        match std::fs::read_to_string(self.path(e.kind, &e.name)) {
            Ok(text) => self.load(e.kind, e.name.clone(), text, true),
            Err(err) => self.error(format!("{}: {err}", e.name)),
        }
    }

    fn load(&mut self, kind: Kind, name: String, text: String, on_disk: bool) {
        self.need_map = None;
        self.kind = kind;
        self.name = name;
        self.on_disk = on_disk;
        self.saved = if on_disk { text.clone() } else { String::new() };
        self.text = text;
        self.confirm = None;
    }

    fn dirty(&self) -> bool {
        !self.on_disk || self.text != self.saved
    }

    fn info(&mut self, m: impl Into<String>) {
        self.push(false, m.into());
    }

    fn error(&mut self, m: impl Into<String>) {
        self.push(true, m.into());
    }

    fn push(&mut self, err: bool, m: String) {
        self.log.push((err, m));
        let n = self.log.len();
        if n > 40 {
            self.log.drain(..n - 40);
        }
    }

    fn new_file(&mut self, kind: Kind, spec: &SceneSpec, player: &str) {
        let base = match kind {
            Kind::Ron => "new_scenario",
            Kind::Rhai => "new_script",
        };
        let mut name = base.to_string();
        let mut i = 2;
        while self.path(kind, &name).exists() {
            name = format!("{base}_{i}");
            i += 1;
        }
        let text = template(kind, &self.scene, &spec.def, player);
        self.load(kind, name, text, false);
        self.info("Новый файл: впиши имя и нажми «Сохранить» (Ctrl+S).");
    }

    fn save(&mut self) {
        let name = self.name.trim().to_string();
        if !valid_name(&name) {
            self.error("Имя файла: буквы, цифры, _ и -, без пробелов и точек.");
            return;
        }
        let path = self.path(self.kind, &name);
        // Новый файл не затирает чужой с тем же именем.
        if path.exists() && (!self.on_disk || name != self.name) {
            self.error(format!("{} уже есть — выбери другое имя.", rel(&path)));
            return;
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&path, &self.text) {
            Ok(()) => {
                self.name = name;
                self.on_disk = true;
                self.saved = self.text.clone();
                self.info(format!("Сохранено: {}", rel(&path)));
                self.rescan();
            }
            Err(e) => self.error(format!("Не сохранить {}: {e}", rel(&path))),
        }
    }
}

fn rel(p: &std::path::Path) -> String {
    let parts: Vec<_> = p.components().rev().take(2).collect();
    parts.iter().rev().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// Строка (с нуля) каждого шага в тексте RON: по порядку вхождений `(at:`
/// после `steps:`, без комментариев. Если число не сошлось с числом шагов,
/// подсветки просто не будет.
fn step_lines(text: &str) -> Vec<usize> {
    let mut lines = vec![];
    let mut in_steps = false;
    for (i, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("");
        let flat: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        if !in_steps {
            if flat.contains("steps:") {
                in_steps = true;
            } else {
                continue;
            }
        }
        lines.extend(std::iter::repeat_n(i, flat.matches("(at:").count()));
    }
    lines
}

/// Какие строки подсветить в момент `t` от начала: шаги, которые идут
/// сейчас (мгновенные — хотя бы 0.6 с, чтобы было видно).
fn active_lines(steps: &[(f32, f32, usize)], t: f32) -> Vec<usize> {
    let mut v: Vec<usize> =
        steps.iter().filter(|(a, e, _)| *a <= t && t < e.max(a + 0.6)).map(|(_, _, l)| *l).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Заготовка нового файла под открытую сцену.
fn template(kind: Kind, scene: &str, def: &SceneDef, player: &str) -> String {
    let nav = def.nav.clone().unwrap_or_default();
    let point = nav.points.keys().next().cloned().unwrap_or_else(|| "0, 0".into());
    let seat = nav.seats.keys().next().cloned();
    let other = def.actors.keys().find(|a| a.as_str() != player).cloned();
    match kind {
        Kind::Ron => {
            let actors: Vec<String> = def.actors.keys().map(|a| format!("\"{a}\"")).collect();
            let mut steps = vec![
                format!("        (at: 0.0, actor: \"camera\", action: Follow(actor: \"{player}\")),"),
                format!("        (at: 0.3, actor: \"{player}\", action: Say(text: \"Привет!\", duration: 2.0)),"),
                format!("        (at: 2.5, actor: \"{player}\", action: WalkTo(to: \"{point}\")),"),
            ];
            if let (Some(o), Some(s)) = (&other, &seat) {
                steps.push(format!("        (at: 3.0, actor: \"{o}\", action: Sit(seat: \"{s}\")),"));
            }
            format!(
                "// Новый сценарий. Время шагов — секунды от «Играть».\n\
                 // Команды: WalkTo(to), Sit(seat), Stand, Say(text, duration), Gesture(name),\n\
                 // Mood(mood), LookAt(target), Cut(view), Follow(actor), Zoom(distance, duration).\n\
                 // Места, точки и виды сцены — в assets/scenes/{scene}.ron (nav, views).\n\
                 Scenario(\n    title: \"Новый сценарий\",\n    format: Vertical,\n    scene: \"{scene}\",\n    \
                 actors: [{}],\n    steps: [\n{}\n    ],\n)\n",
                actors.join(", "),
                steps.join("\n")
            )
        }
        Kind::Rhai => {
            let mut s = format!(
                "// Новый скрипт. Команды: walk, sit, stand, say, gesture, mood, look_at,\n\
                 // turn, teleport, cut, follow, shot, wait, wait_idle, wait_all, state, print.\n\
                 // Команды одного актёра встают в очередь, разные актёры играют вместе.\n\n\
                 follow(\"{player}\");\nsay(\"{player}\", \"Привет!\", 2.0);\nwalk(\"{player}\", \"{point}\");\n"
            );
            if let (Some(o), Some(seat)) = (&other, &seat) {
                s.push_str(&format!("sit(\"{o}\", \"{seat}\");\n"));
            }
            s.push_str(&format!("wait_idle(\"{player}\");\ngesture(\"{player}\", \"Wave\");\n"));
            s
        }
    }
}

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .init_resource::<ViewArea>()
            .add_systems(Startup, setup.after(scene::setup))
            .add_systems(EguiPrimaryContextPass, panel)
            .add_systems(
                Update,
                (hotkeys.run_if(not(crate::live::ui_keyboard)), apply)
                    .chain()
                    .after(crate::live::LiveSet)
                    .before(crate::player::tick),
            );
    }
}

/// Своя камера для панели поверх кадра: не стирает картинку, рисует на всё окно.
fn setup(mut commands: Commands, mut settings: ResMut<EguiGlobalSettings>) {
    settings.auto_create_primary_context = false;
    // Кадр под панелью виден: панель кладётся поверх с прозрачностью.
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        bevy::camera::visibility::RenderLayers::none(),
        Camera {
            order: 10,
            output_mode: bevy::camera::CameraOutputMode::Write {
                blend_state: Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

fn hotkeys(keys: Res<ButtonInput<KeyCode>>, mut ed: ResMut<Editor>, spec: Res<SceneSpec>) {
    if keys.just_pressed(KeyCode::Tab) {
        ed.open = !ed.open;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        let f = if spec.format.is_vertical() { Format::Landscape } else { Format::Vertical };
        ed.queue.push(Do::Format(f));
    }
    if keys.just_pressed(KeyCode::F11) {
        ed.queue.push(Do::Fullscreen);
    }
}

/// Рисует панель. Сцену не трогает: нажатия копит в `queue`.
fn panel(
    mut contexts: EguiContexts,
    mut ed: ResMut<Editor>,
    mut area: ResMut<ViewArea>,
    spec: Res<SceneSpec>,
    live: Res<Live>,
    windows: Query<&Window, With<PrimaryWindow>>,
) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    let fullscreen = windows.single().is_ok_and(|w| !matches!(w.mode, WindowMode::Windowed));
    let mut root = egui::Ui::new(
        ctx.clone(),
        "editor_root".into(),
        egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()),
    );
    if !ed.open {
        area.left = 0.0;
        egui::Area::new("editor_open".into()).fixed_pos(egui::pos2(8.0, 8.0)).show(&ctx, |ui| {
            if ui.button("☰ Сценарии (Tab)").clicked() {
                ed.open = true;
            }
        });
        return Ok(());
    }
    let ed = &mut *ed;
    let width = egui::Panel::left("editor")
        .resizable(true)
        .default_size(PANEL_WIDTH - 2.0)
        .size_range(280.0..=900.0)
        .show(&mut root, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Сценарии");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Скрыть").on_hover_text("Tab").clicked() {
                        ed.open = false;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label("Кадр:");
                let v = spec.format.is_vertical();
                if ui.selectable_label(!v, "16:9 игра").clicked() && v {
                    ed.queue.push(Do::Format(Format::Landscape));
                }
                if ui.selectable_label(v, "9:16 шортс").clicked() && !v {
                    ed.queue.push(Do::Format(Format::Vertical));
                }
                let fs = if fullscreen { "Окно" } else { "Весь экран" };
                if ui.button(fs).on_hover_text("F11").clicked() {
                    ed.queue.push(Do::Fullscreen);
                }
            });
            ui.separator();

            let mut pick = None;
            let mut map_pick = None;
            egui::ScrollArea::vertical().id_salt("files").max_height(300.0).show(ui, |ui| {
                ui.label(egui::RichText::new("Карты").strong());
                ui.horizontal_wrapped(|ui| {
                    for m in &ed.maps {
                        let current = *m == ed.scene;
                        if ui.selectable_label(current, m).on_hover_text("Перезапустить игру на этой карте").clicked()
                            && !current
                        {
                            map_pick = Some(m.clone());
                        }
                    }
                });
                for (kind, title) in [(Kind::Ron, "RON — сценарии"), (Kind::Rhai, "Rhai — скрипты")] {
                    ui.label(egui::RichText::new(title).strong());
                    for f in ed.files.iter().filter(|f| f.kind == kind) {
                        let current = ed.on_disk && ed.kind == f.kind && ed.name == f.name;
                        // У сценария для другой карты — её имя рядом.
                        let map = ed.ron_maps.get(&f.name).filter(|m| kind == Kind::Ron && **m != ed.scene);
                        let label = match map {
                            Some(m) => format!("   {}.{}   · карта {m}", f.name, kind.ext()),
                            None => format!("   {}.{}", f.name, kind.ext()),
                        };
                        if ui.selectable_label(current, label).clicked() && !current {
                            pick = Some(f.clone());
                        }
                    }
                }
            });
            if let Some(m) = map_pick {
                if ed.dirty() && ed.confirm_map.as_ref() != Some(&m) {
                    ed.error(format!(
                        "В «{}» есть несохранённые правки. Сохрани или щёлкни карту «{m}» ещё раз — правки пропадут.",
                        ed.name
                    ));
                    ed.confirm_map = Some(m);
                } else {
                    ed.queue.push(Do::OpenMap(m));
                }
            }
            if let Some(f) = pick {
                if ed.dirty() && ed.confirm.as_ref() != Some(&f) {
                    ed.error(format!("В «{}» есть несохранённые правки. Щёлкни «{}» ещё раз, чтобы открыть без сохранения.", ed.name, f.name));
                    ed.confirm = Some(f);
                } else {
                    ed.open_entry(&f);
                }
            }
            ui.horizontal(|ui| {
                if ui.button("+ сценарий RON").clicked() {
                    ed.new_file(Kind::Ron, &spec, &live.player);
                }
                if ui.button("+ скрипт Rhai").clicked() {
                    ed.new_file(Kind::Rhai, &spec, &live.player);
                }
            });
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Файл:");
                ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(170.0));
                ui.label(format!(".{}", ed.kind.ext()));
                let mark = if ed.dirty() { "Сохранить •" } else { "Сохранить" };
                if ui.button(mark).on_hover_text("Ctrl+S").clicked() {
                    ed.save();
                }
            });
            ui.horizontal(|ui| {
                if ui.button("▶ Играть").on_hover_text("Ctrl+Enter").clicked() {
                    ed.queue.push(Do::Play);
                }
                if ui.button("■ Стоп").clicked() {
                    ed.queue.push(Do::Stop);
                }
                if ui.button("⟲ Заново").on_hover_text("Сцена в начало и снова «Играть»").clicked() {
                    ed.queue.push(Do::Restart);
                }
                let rec = match &ed.recording {
                    Some(r) => format!("Пишу видео… {} с", r.seconds()),
                    None => "Записать видео".to_string(),
                };
                let can = ed.kind == Kind::Ron && ed.recording.is_none();
                let hint = if ed.kind == Kind::Ron {
                    "Видео 9:16 или 16:9 в папку out/ (отдельным окном)"
                } else {
                    "Записать можно сценарий RON; скрипт Rhai играет только в живом окне"
                };
                if ui.add_enabled(can, egui::Button::new(rec)).on_hover_text(hint).on_disabled_hover_text(hint).clicked() {
                    ed.queue.push(Do::Record);
                }
            });
            if let Some(m) = ed.need_map.clone() {
                if ui.button(format!("Открыть карту «{m}»")).on_hover_text("Игра перезапустится на этой карте с этим файлом").clicked() {
                    ed.queue.push(Do::OpenMap(m));
                }
            }

            // Сообщения и ошибки.
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("log").max_height(96.0).stick_to_bottom(true).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if ed.log.is_empty() {
                        ui.weak("Здесь будут ошибки и сообщения.");
                    }
                    for (err, m) in &ed.log {
                        let color = if *err { egui::Color32::from_rgb(255, 110, 100) } else { ui.visuals().weak_text_color() };
                        ui.label(egui::RichText::new(m).color(color));
                    }
                });
            });

            // Редактор кода — всё оставшееся место.
            // Строки, которые сейчас исполняются, — с жёлтым фоном.
            let hl = ed.highlight.clone();
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let color = ui.visuals().widgets.inactive.text_color();
                let mut job = egui::text::LayoutJob::default();
                for (i, line) in buf.as_str().split_inclusive('\n').enumerate() {
                    let on = hl.binary_search(&i).is_ok();
                    job.append(
                        line,
                        0.0,
                        egui::TextFormat {
                            font_id: font.clone(),
                            color: if on { egui::Color32::BLACK } else { color },
                            background: if on { egui::Color32::from_rgb(250, 210, 90) } else { egui::Color32::TRANSPARENT },
                            ..Default::default()
                        },
                    );
                }
                job.wrap.max_width = wrap;
                ui.painter().layout_job(job)
            };
            egui::ScrollArea::both().id_salt("code").auto_shrink([false, false]).show(ui, |ui| {
                ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(&mut ed.text)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .lock_focus(true)
                        .layouter(&mut layouter),
                );
            });
        })
        .response
        .rect
        .width();
    area.left = width;

    let (save, play) = ctx.input(|i| (i.modifiers.command && i.key_pressed(egui::Key::S), i.modifiers.command && i.key_pressed(egui::Key::Enter)));
    if save {
        ed.save();
    }
    if play {
        ed.queue.push(Do::Play);
    }
    Ok(())
}

/// Перезапуск игры на карте `map` с открытым файлом. Правки сохраняются,
/// если файл уже есть на диске.
fn open_map(ed: &mut Editor, map: &str, vertical: bool) {
    if ed.on_disk && ed.dirty() {
        ed.save();
    }
    // Сценарий RON — в своём формате кадра.
    let vertical = match ed.kind {
        Kind::Ron => Scenario::from_ron(&ed.text).map(|s| s.format.is_vertical()).unwrap_or(vertical),
        Kind::Rhai => vertical,
    };
    if let Some(r) = ed.recording.take() {
        ed.info(format!("Запись {} продолжится сама.", r.video.display()));
    }
    let err = crate::launch::relaunch(crate::launch::Relaunch {
        scene: map,
        vertical,
        edit: ed.current_path(),
        keep: &ed.keep_args,
    });
    ed.error(err);
}

/// Запись открытого сценария RON в видео отдельным процессом.
fn record(ed: &mut Editor) {
    if ed.kind != Kind::Ron {
        ed.error("Записать можно сценарий RON; скрипт Rhai играет только в живом окне.");
        return;
    }
    if let Err(e) = Scenario::from_ron(&ed.text) {
        ed.error(format!("RON: {e}"));
        return;
    }
    let path = ed.path(Kind::Ron, &ed.name);
    if ed.dirty() || !path.exists() {
        ed.on_disk = ed.on_disk && path.exists();
        ed.save();
        if ed.dirty() {
            return; // не сохранилось — ошибка уже в логе
        }
    }
    match crate::launch::Recording::start(&ed.assets, &path, &ed.name) {
        Ok(r) => {
            ed.info(format!(
                "Записываю {}: откроется отдельное окно, оно закроется само. Игру можно не трогать.",
                r.video.display()
            ));
            ed.recording = Some(r);
        }
        Err(e) => ed.error(e),
    }
}

/// Сцена, к которой относится сценарий: открытая или с той же картой
/// (те же актёры и разметка), например camper_inside для camper.
fn scene_for(ed: &Editor, spec: &SceneSpec, sc: &Scenario) -> Result<Option<SceneDef>, String> {
    if sc.scene == ed.scene {
        return Ok(None);
    }
    let path = scene_core::set::scene_path(&ed.assets, &sc.scene);
    let other = SceneDef::load(&path)?;
    let same_actors = other.actors.keys().eq(spec.def.actors.keys());
    if same_actors && other.nav.is_some() && other.nav == spec.def.nav {
        Ok(Some(other))
    } else {
        Err(format!(
            "Сценарий для сцены «{}», а в окне «{}». Запусти: --play {}",
            sc.scene, ed.scene, sc.scene
        ))
    }
}

/// Всё, что нужно, чтобы вернуть сцену в начало.
#[derive(bevy::ecs::system::SystemParam)]
struct Stage<'w, 's> {
    commands: Commands<'w, 's>,
    spawned: Query<'w, 's, Entity, With<Spawned>>,
    actors: Query<'w, 's, (Entity, &'static Actor, &'static mut Transform, &'static mut Stance), Without<CameraRig>>,
    camera: Query<'w, 's, (&'static mut CameraRig, &'static mut Projection)>,
    assets: Res<'w, SceneAssets>,
}

#[allow(clippy::too_many_arguments)]
fn apply(
    mut ed: ResMut<Editor>,
    link: Res<LiveLink>,
    mut live: ResMut<Live>,
    mut player: ResMut<Player>,
    mut spec: ResMut<SceneSpec>,
    mut aspect: ResMut<FrameAspect>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut world: Stage,
) {
    // Как идёт скрипт из панели.
    let mut script_line = None;
    if let Some(id) = ed.run {
        if let Some(v) = link.scripts.status(id) {
            script_line = v["line"].as_u64().map(|l| l as usize);
            if v["done"] == true {
                for line in v["output"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    ed.info(format!("print: {line}"));
                }
                match v["error"].as_str() {
                    Some(e) => ed.error(format!("Скрипт: {e}")),
                    None => ed.info("Скрипт закончился."),
                }
                ed.run = None;
                ed.played = None;
            }
        }
    }
    // Подсветка: только пока в редакторе тот же текст, что играет.
    ed.highlight = match &ed.played {
        Some(p) if p.text == ed.text => match ed.kind {
            Kind::Rhai => script_line.map(|l| vec![l.saturating_sub(1)]).unwrap_or_default(),
            Kind::Ron => active_lines(&p.steps, player.time - p.start),
        },
        _ => vec![],
    };
    // Как идёт запись ролика.
    if let Some(res) = ed.recording.as_mut().and_then(|r| r.poll()) {
        let r = ed.recording.take().unwrap();
        match res {
            Ok(()) => {
                ed.info(format!("Видео готово ({} с): {}", r.seconds(), r.video.display()));
                r.reveal();
            }
            Err(e) => ed.error(format!("Запись: {e}")),
        }
    }
    if let Some(t) = ed.autoplay {
        if player.time >= t {
            ed.autoplay = None;
            ed.queue.push(Do::Play);
        }
    }

    let queue = std::mem::take(&mut ed.queue);
    for d in queue {
        match d {
            Do::Format(f) => set_format(f, &mut spec, &mut aspect),
            Do::Fullscreen => {
                if let Ok(mut w) = windows.single_mut() {
                    w.mode = match w.mode {
                        WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
                        _ => WindowMode::Windowed,
                    };
                }
            }
            Do::Stop => {
                let scripts = link.scripts.stop_all();
                let steps = player.timeline.drop_pending();
                freeze(&mut world, &mut live, player.time);
                ed.run = None;
                ed.played = None;
                ed.info(format!("Стоп: скриптов остановлено {scripts}, шагов снято {steps}."));
            }
            Do::Restart => {
                let def = spec.def.clone();
                reset(&mut world, &link, &mut live, &mut player, &spec, &def, true);
                ed.info("Сцена в начале.");
                play(&mut ed, &link, &mut live, &mut player, &mut spec, &mut aspect, &mut world);
            }
            Do::Play => play(&mut ed, &link, &mut live, &mut player, &mut spec, &mut aspect, &mut world),
            Do::OpenMap(m) => open_map(&mut ed, &m, spec.format.is_vertical()),
            Do::Record => record(&mut ed),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn play(
    ed: &mut Editor,
    link: &LiveLink,
    live: &mut Live,
    player: &mut Player,
    spec: &mut SceneSpec,
    aspect: &mut FrameAspect,
    world: &mut Stage,
) {
    match ed.kind {
        Kind::Rhai => {
            if ed.run.is_some() {
                link.scripts.stop_all();
            }
            let bridge = crate::mcp::Bridge { tx: link.tx.clone() };
            let v = link.scripts.run(bridge, ed.text.clone(), std::time::Duration::ZERO);
            ed.run = v["id"].as_u64();
            ed.played = Some(Played { text: ed.text.clone(), start: player.time, steps: vec![] });
            ed.info(format!("Играет скрипт {}.rhai", ed.name));
        }
        Kind::Ron => {
            let sc = match Scenario::from_ron(&ed.text) {
                Ok(s) => s,
                Err(e) => {
                    ed.error(format!("RON: {e}"));
                    return;
                }
            };
            let other = match scene_for(ed, spec, &sc) {
                Ok(o) => o,
                Err(e) => {
                    let exists = ed.maps.contains(&sc.scene);
                    ed.error(if exists { format!("Сценарий для карты «{}» — нажми «Открыть карту».", sc.scene) } else { e });
                    ed.need_map = exists.then(|| sc.scene.clone());
                    return;
                }
            };
            let def = other.unwrap_or_else(|| spec.def.clone());
            let (expanded, origin) = match Director::expand_traced(&sc, &def) {
                Ok(s) => s,
                Err(e) => {
                    ed.error(e);
                    return;
                }
            };
            let mut errors: Vec<String> = sc.validate().iter().map(|e| e.to_string()).collect();
            errors.extend(expanded.validate_with_scene(&def).iter().map(|e| e.to_string()));
            if !errors.is_empty() {
                for e in errors.into_iter().take(8) {
                    ed.error(e);
                }
                return;
            }
            // Кадр — как в сценарии (шортс или 16:9).
            set_format(sc.format, spec, aspect);
            reset(world, link, live, player, spec, &def, false);
            let now = player.time;
            let mut shifted = expanded.clone();
            for s in &mut shifted.steps {
                s.at += now;
            }
            // Актёры сценария заняты до своего последнего шага: клавиши и MCP
            // встанут в очередь после.
            for s in &shifted.steps {
                if let Some(p) = live.director.actors.get_mut(&s.actor) {
                    p.busy_until = p.busy_until.max(s.end());
                }
            }
            player.timeline = Timeline::new(&shifted);
            player.length = now + sc.length();
            ed.run = None;
            // Где в тексте каждый шаг и когда он кончается (с учётом путей,
            // которые режиссёр построил из WalkTo и Sit).
            let lines = step_lines(&ed.text);
            let steps = if lines.len() == sc.steps.len() {
                sc.steps
                    .iter()
                    .enumerate()
                    .map(|(i, st)| {
                        let end = expanded
                            .steps
                            .iter()
                            .zip(&origin)
                            .filter(|(_, o)| **o == i)
                            .map(|(e, _)| e.end())
                            .fold(st.at, f32::max);
                        (st.at, end, lines[i])
                    })
                    .collect()
            } else {
                vec![]
            };
            ed.played = Some(Played { text: ed.text.clone(), start: now, steps });
            ed.info(format!("Играет «{}», {:.1} с.", sc.title, sc.length()));
        }
    }
}

/// 16:9 или 9:16: кадр и точки съёмки сцены. Окно не трогаем: кадр сам
/// встаёт в нём с полями. Если менять размер окна из программы, рендер на
/// кадр-другой видит старую поверхность и новый размер глубины — и падает
/// (так вылетало переключение на 9:16).
fn set_format(f: Format, spec: &mut SceneSpec, aspect: &mut FrameAspect) {
    let (w, h) = f.resolution();
    spec.format = f;
    aspect.width = w;
    aspect.height = h;
}

/// Стоп: актёры замирают там, где были; режиссёр снова берёт их положения.
fn freeze(world: &mut Stage, live: &mut Live, now: f32) {
    for (e, a, _, _) in &world.actors {
        world.commands.entity(e).remove::<(PathTween, SeatTween, StepTween, Tween)>();
        if let Some(p) = live.director.actors.get_mut(&a.0) {
            p.busy_until = p.busy_until.min(now);
        }
    }
}

/// Сцена в начальное положение из описания сцены `def`.
fn reset(
    world: &mut Stage,
    link: &LiveLink,
    live: &mut Live,
    player: &mut Player,
    spec: &SceneSpec,
    def: &SceneDef,
    follow_player: bool,
) {
    link.scripts.stop_all();
    for e in &world.spawned {
        world.commands.entity(e).despawn();
    }
    let format = spec.format;
    let director = Director::new(def, format);
    for (e, a, mut t, mut st) in &mut world.actors {
        world.commands.entity(e).remove::<(PathTween, SeatTween, StepTween, Tween)>().insert(ActorMood(Default::default()));
        let Some(ad) = def.actors.get(&a.0) else { continue };
        *t = Transform::from_translation(scene::v3(*ad.spawn.get(format)))
            .with_rotation(Quat::from_rotation_y(ad.yaw.to_radians()));
        world.commands.entity(e).insert(InitialTransform(*t));
        let plan = director.actors.get(&a.0);
        *st = Stance {
            yaw: ad.yaw.to_radians(),
            sit: ad.pose == scene_core::rig::Stance::Sit,
            seat: plan.and_then(|p| p.seat.clone()),
            hover: plan.map(|p| p.hover).unwrap_or(0.0),
        };
    }
    live.director = director;
    player.timeline = Timeline::new(&Scenario {
        title: String::new(),
        format,
        scene: spec.def.name.clone(),
        cover: None,
        actors: vec![],
        steps: vec![],
    });

    // Камера: за спиной игрока или в начальную точку съёмки сцены.
    let cam = def.camera.get(format);
    let player_entity = world.assets.actors.get(&live.player).copied();
    let camera = world.assets.camera;
    world.commands.entity(camera).remove::<(ShotTween, ZoomTween, StepTween)>();
    if let Ok((mut rig, mut proj)) = world.camera.get_mut(camera) {
        rig.target = scene::v3(cam.target);
        rig.dir = scene::v3(cam.direction).normalize_or(Vec3::Z);
        rig.distance = cam.distance;
        rig.initial_target = rig.target;
        rig.initial_distance = rig.distance;
        rig.follow = None;
        if let Projection::Perspective(p) = proj.as_mut() {
            p.fov = cam.fov.unwrap_or(45.0).to_radians();
        }
        if follow_player {
            rig.follow = player_entity;
            rig.distance = 4.5;
            rig.dir = Vec3::new(rig.dir.x, 0.35, rig.dir.z).normalize_or(Vec3::new(0.0, 0.35, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camper() -> SceneDef {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenes/camper.ron");
        SceneDef::load(path).unwrap()
    }

    #[test]
    fn templates_are_valid() {
        let def = camper();
        let ron = template(Kind::Ron, "camper", &def, "aleksey");
        let sc = Scenario::from_ron(&ron).expect("шаблон RON читается");
        assert!(sc.validate().is_empty(), "{:?}", sc.validate());
        let expanded = Director::expand(&sc, &def).expect("режиссёр раскладывает шаблон");
        assert!(expanded.validate_with_scene(&def).is_empty());
        let rhai = template(Kind::Rhai, "camper", &def, "aleksey");
        rhai::Engine::new().compile(&rhai).expect("шаблон Rhai компилируется");
    }

    #[test]
    fn step_lines_follow_the_text() {
        let text = include_str!("../../../assets/scenarios/camper_workday.ron");
        let sc = Scenario::from_ron(text).unwrap();
        let lines = step_lines(text);
        assert_eq!(lines.len(), sc.steps.len());
        let src: Vec<&str> = text.lines().collect();
        assert!(src[lines[0]].contains("Zoom"));
        assert!(src[*lines.last().unwrap()].contains("Nod"));
        // во время прогулки к костру (WalkTo/Sit) подсвечен шаг Sit
        let def = camper_inside();
        let (ex, origin) = Director::expand_traced(&sc, &def).unwrap();
        let sit = sc.steps.iter().position(|s| matches!(s.action, scene_core::Action::Sit { .. })).unwrap();
        let end = ex.steps.iter().zip(&origin).filter(|(_, o)| **o == sit).map(|(e, _)| e.end()).fold(0.0, f32::max);
        assert!(end > sc.steps[sit].at + 3.0, "путь к костру длинный");
        let steps = vec![(sc.steps[sit].at, end, lines[sit])];
        assert_eq!(active_lines(&steps, sc.steps[sit].at + 2.0), vec![lines[sit]]);
        assert!(active_lines(&steps, end + 1.0).is_empty());
    }

    fn camper_inside() -> SceneDef {
        SceneDef::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenes/camper_inside.ron")).unwrap()
    }

    #[test]
    fn file_names() {
        assert!(valid_name("evening_2"));
        assert!(valid_name("вечер-у-костра"));
        assert!(!valid_name("../x"));
        assert!(!valid_name("a b"));
        assert!(!valid_name(""));
    }
}
