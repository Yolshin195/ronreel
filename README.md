# ronreel — конвейер 3D-сцен по текстовому сценарию

Ролик описывается текстовым сценарием в RON (его можно генерировать и
перегенерировать), а Bevy его проигрывает. Персонажи пока из примитивов:
Алексей — капсула с головой, собеседник — оригинальный светящийся
бирюзовый куб с глазами. Позже заменим на glTF-модели.

## Структура

- `crates/scene_core` — формат сценария (`Scenario`, `Step`, `enum Action`),
  формат сцены (`SceneDef`), загрузка RON, проверка и `Timeline`. Без Bevy, тесты идут без видеокарты.
- `crates/scene_app` — проигрыватель на Bevy 0.20: сцена, плагин
  `ScenarioPlugin`, обработчики действий (`actions.rs`).
- `assets/scenes/office.ron` — декорация: пол, свет, камера, актёры.
- `assets/models/` — библиотека моделей glTF (`<имя>.glb`), пока пустая.
- `assets/scenarios/first.ron` — первый ролик «Привет, начнём новую идею?», вертикальный 9:16.
- `assets/scenarios/first_landscape.ron` — тот же ролик в горизонтальном 16:9.
- `docs/*.png` — кадры первого ролика (вертикальные 1080x1920 и горизонтальный).
- `assets/fonts/DejaVuSans.ttf` — шрифт с кириллицей (встроенный шрифт Bevy её не рисует).

## Запуск

```bash
cargo test -p scene_core                     # тесты RON и timeline
cargo run -p scene_core --bin scenario-check -- assets/scenarios/first.ron   # проверка без окна
cargo run -p scene_app --release             # окно со сценой (first.ron)
cargo run -p scene_app --release -- путь/к/другому.ron
```

В окне: **Пробел** — пауза, **R** — сначала.

Кадры в PNG без участия человека (заготовка под запись видео):

```bash
SCENE_SHOTS=4.5,8.5,14.5 SCENE_SHOTS_DIR=shots cargo run -p scene_app --release
```

Сохранит кадры на этих секундах в полном размере кадра (для вертикального
1080x1920), без служебной строки, и закроет окно. Примеры — в `docs/`.

## Вертикальные ролики (Shorts, Reels)

Формат задаётся в сценарии полем `format`:

- `Vertical` — 9:16, 1080x1920. Это значение по умолчанию, если поля нет.
- `Landscape` — 16:9, 1920x1080.
- `Custom(width: 720, height: 1280)` — любой размер.

Под формат меняется раскладка сцены (`Layout` в `scene_app/src/scene.rs`):
в вертикальном кадре карточки идут столбиком над героями, экран «сцены в
сцене» встаёт сверху, камера смотрит выше. Координаты в `MoveTo` пишутся
под выбранный формат, поэтому у вертикального и горизонтального ролика
свои файлы сценария.

Окно предпросмотра уменьшено (для вертикали 540x960), композиция та же,
что в кадрах: размер текста масштабируется от короткой стороны кадра.
Свой масштаб окна: `SCENE_PREVIEW_SCALE=0.4`.

Первая сборка Bevy долгая (несколько минут). Bevy собран без звука, геймпадов
и wayland, чтобы не тянуть системные библиотеки. На Linux нужны `libx11`,
`libxkbcommon-x11` и драйвер Vulkan; на macOS ничего не нужно.

## Формат сценария

```ron
Scenario(
    title: "Привет, начнём новую идею?",
    format: Vertical,                     // Vertical | Landscape | Custom(width, height)
    actors: ["aleksey", "cube"],          // camera и scene есть всегда
    steps: [
        (at: 0.5, actor: "aleksey", action: Say(text: "Привет!", duration: 1.5)),
        (at: 1.5, actor: "cube", action: MoveTo(x: 1.4, y: 1.6, z: 0.0, duration: 1.0)),
        (at: 6.0, actor: "camera", action: Zoom(distance: 9.0, duration: 2.0)),
        (at: 6.5, actor: "scene", action: SpawnCards(titles: ["Попаданец", "Бортовой журнал"])),
        (at: 10.0, actor: "aleksey", action: PickCard(title: "Попаданец")),
        (at: 11.0, actor: "scene", action: ShowSceneInScene),
    ],
)
```

- `at` — секунды от начала, порядок в файле не важен (сортируется, при равном
  времени сохраняется порядок файла).
- Длинные действия: `MoveTo`, `Zoom` (обязательный `duration`), `Say`
  (`duration` необязателен, по умолчанию 3 с). Остальные мгновенные.
- `MoveTo` с актёром `camera` двигает точку, на которую смотрит камера.
- Реплика `Say` у `camera`/`scene` показывается субтитром внизу.

## Сцены и модели

Сценарий говорит, что происходит, а сцена — где и кто. Сцена лежит в
`assets/scenes/<имя>.ron`, сценарий ссылается на неё полем
`scene: "office"` (по умолчанию `office`).

Модели делаются один раз (в Blender или скриптом), экспортируются в glTF
binary и кладутся в `assets/models/<имя>.glb`. Сцена собирается текстом
из этой библиотеки. Пока файла модели нет, рисуется заглушка из `shape`
(для объекта) или `parts` (для актёра), а при запуске печатается список
недостающих моделей.

```ron
SceneDef(
    name: "office",
    background: (0.08, 0.09, 0.13),        // цвет фона, sRGB 0..1
    ambient: 400.0,                          // рассеянный свет
    lights: [
        Directional(illuminance: 6000.0, from: (4.0, 8.0, 5.0), to: (0.0, 0.0, 0.0), shadows: true),
        // Point(intensity: 100000.0, position: (0.0, 3.0, 2.0), color: (1.0, 0.9, 0.8)),
    ],
    objects: [
        (name: "floor", shape: Plane(width: 30.0, depth: 30.0), color: (0.18, 0.2, 0.26)),
        // стол из библиотеки, пока модели нет — коробка:
        // (name: "desk", model: "desk", shape: Box(x: 1.6, y: 0.75, z: 0.8),
        //  position: (1.0, 0.375, -1.0), rotation: (0.0, 30.0, 0.0)),
    ],
    actors: {
        "cube": (
            spawn: (vertical: (2.5, 5.5, -2.0), landscape: (4.5, 3.5, -2.0)),
            bubble_height: 0.6,                // где показывать реплику
            model: "glow_cube",                // assets/models/glow_cube.glb, если есть
            parts: [(shape: Box(x: 0.6, y: 0.6, z: 0.6), color: (0.3, 0.95, 0.85), emissive: (0.4, 2.2, 1.9))],
        ),
    },
    camera: (
        vertical: (target: (0.0, 2.3, 0.0), direction: (0.0, 0.2, 1.0), distance: 7.5),
        landscape: (target: (0.0, 1.3, 0.0), direction: (0.0, 0.3, 1.0), distance: 6.0),
    ),
)
```

Фигуры: `Box(x, y, z)`, `Sphere(radius)`, `Capsule(radius, length)`,
`Cylinder(radius, height)`, `Plane(width, depth)`. У объекта есть
`position`, `rotation` (градусы вокруг X, Y, Z), `scale`, `color`,
`emissive` (свечение). Позиция актёра и камера задаются отдельно для
вертикального и горизонтального кадра.

### Как сделать новую сцену

1. Скопировать `assets/scenes/office.ron` в `assets/scenes/<имя>.ron`,
   поменять `name`, объекты, свет и камеру.
2. Актёры сценария (`actors: [...]`) должны быть в `actors` сцены, иначе
   запуск остановится с ошибкой.
3. В сценарии указать `scene: "<имя>"`.
4. Проверить без окна: `cargo run -p scene_core --bin scenario-check -- assets/scenarios/<файл>.ron`.
   Покажет ошибки и модели, которых ещё нет.
5. Когда появится модель, положить `<имя>.glb` в `assets/models/` и
   прописать `model: "<имя>"` — заглушка заменится моделью сама.

## Как работает timeline

`Timeline::advance(t)` каждый кадр возвращает шаги, которые пора запустить,
каждый ровно один раз (после долгого кадра — все пропущенные по порядку).
`Timeline::progress(i, t)` даёт прогресс длинного шага от 0.0 до 1.0;
по нему `MoveTo` и `Zoom` двигают объекты с плавным разгоном.

## Как добавить новое действие

1. В `crates/scene_core/src/scenario.rs` добавить вариант в `enum Action`,
   например `Jump { height: f32, duration: f32 }`.
2. Там же дописать его в `Action::duration()` и `Action::name()`
   (компилятор подскажет: `match` без `_`).
3. Добавить тест парсинга в `scenario.rs` и, если действие длинное,
   проверить его прогресс в `timeline.rs`. `cargo test -p scene_core`.
4. В `crates/scene_app/src/actions.rs` добавить ветку в `start()`:
   мгновенное действие делает всё сразу, длинное вешает на сущность
   компонент с номером шага (как `StepTween`), а система в `player.rs`
   каждый кадр берёт `timeline.progress(step, time)` и применяет его.
5. Использовать в RON: `(at: 3.0, actor: "cube", action: Jump(height: 1.0, duration: 0.5))`.

## Что дальше

- Залить в репозиторий ronreel на GitHub.
- `ShowSceneInScene` сейчас заглушка (экран с мини-сценой, которая собирается
  по частям). Настоящий вариант — вторая камера с рендером в текстуру.
- Сделать модели Алексея и куба в `assets/models/`, собрать кадры в видео.
