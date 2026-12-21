---
name: ronreel-set-decorator
description: Собирает декорации (сцены) для ronreel — файлы assets/scenes/*.ron из примитивов и моделей glTF библиотеки assets/models, со светом, камерой и позициями актёров. Используй, когда просят новую сцену, площадку, интерьер, свет, камеру, добавить объект или модель в ролик ronreel.
---

# Декоратор сцен ronreel

Сцена — это текстовый файл `assets/scenes/<имя>.ron`: что стоит на площадке,
как она освещена, откуда смотрит камера и где стоят актёры. Сценарии
ссылаются на неё полем `scene: "<имя>"`. Модели делаются один раз (Blender
или скриптом) и лежат в библиотеке `assets/models/<имя>.glb`; сцену ты
собираешь текстом из этой библиотеки и примитивов.

## Формат

```ron
SceneDef(
    name: "office",                        // = имя файла; буквы, цифры, _ и -
    background: (0.08, 0.09, 0.13),        // цвет фона, sRGB 0..1
    ambient: 300.0,                        // рассеянный свет (по умолчанию 400)
    look: ( /* вид кадра, см. ниже; можно не писать — всё включено */ ),
    lights: [
        // color — цвет света, по умолчанию белый
        Directional(illuminance: 5000.0, from: (-4.0, 8.0, 6.0), to: (0.0, 0.0, 0.0), shadows: true, color: (1.0, 0.92, 0.82)),
        // range — дальность света в метрах (по умолчанию 20)
        Point(intensity: 90000.0, position: (0.0, 3.0, 2.0), color: (1.0, 0.9, 0.8), range: 10.0),
    ],
    objects: [ /* Object, см. ниже */ ],
    actors: {
        "aleksey": ( /* ActorDef */ ),
        "cube": ( /* ActorDef */ ),
    },
    camera: (
        vertical: (target: (0.0, 2.3, 0.0), direction: (0.0, 0.2, 1.0), distance: 7.5),
        landscape: (target: (0.0, 1.3, 0.0), direction: (0.0, 0.3, 1.0), distance: 6.0),
    ),
)
```

### Object (объект декорации или часть актёра)

```ron
(
    name: "desk",                      // для читаемости
    model: "desk",                     // необязательно: assets/models/desk.glb
    shape: Box(x: 1.6, y: 0.75, z: 0.8), // обязательно: вид, пока модели нет
    color: (0.55, 0.4, 0.3),           // sRGB 0..1, "#8A5A3C" или имя из look.palette; по умолчанию белый
    emissive: (0.4, 2.2, 1.9),         // свечение, линейный RGB, можно > 1
    position: (1.0, 0.375, -1.0),      // по умолчанию (0, 0, 0)
    rotation: (0.0, 30.0, 0.0),        // градусы вокруг X, Y, Z
    scale: (1.0, 1.0, 1.0),
)
```

Фигуры: `Box(x, y, z)`, `Sphere(radius)`, `Capsule(radius, length)`,
`Cylinder(radius, height)`, `Cone(radius, height)`, `Plane(width, depth)`. Все размеры `> 0`, в метрах.
Позиция — центр фигуры (коробка высотой 0.75 на полу стоит на `y = 0.375`).

Если `model` указан и файл есть — рисуется модель (масштаб и поворот
применяются к ней), иначе фигура `shape`. Так сцена работает до того,
как модель сделана.

### Вид кадра `look` и студийный свет

Движок сам включает HDR, тонмаппинг, bloom, туман, глубину резкости,
виньетку, ambient occlusion, мягкие тени, цветокоррекцию, обводку контуров
и живую камеру.
Блок `look` меняет детали; `None` выключает эффект.

```ron
look: (
    palette: { "wall": "#3A2C28", "wood": "#9A6A44", "warm": "#FFB466" },  // 5–6 цветов
    tonemapping: TonyMcMapface,            // None, Reinhard, AcesFitted, AgX, BlenderFilmic
    exposure: 0.0,                         // стопы
    grading: (saturation: 1.08, contrast: 1.06, temperature: 0.0),
    bloom: (intensity: 0.22),              // или None
    fog: (color: "wall", start: 8.0, end: 22.0),  // цвет по умолчанию = background
    dof: (aperture: 2.8),                  // меньше — сильнее размытие фона; focus: 6.0 — вручную
    vignette: (intensity: 0.35, radius: 0.85),
    ao: true,
    soft_shadows: true,
    camera: (sway: 0.8, push: 0.06),       // или None — неподвижная камера
    outline: (width: 0.012),               // обводка контуров; цвет color: "#121522"; или None
)
```

Правила, чтобы кадр выглядел как у студии, а не как поделка:

1. **Палитра**: 5–6 именованных цветов в `look.palette`, все объекты
   красятся ими (`color: "wood"`). Один тёплый акцент против холодной базы
   (или наоборот). Не больше одного-двух насыщенных цветов.
2. **Свет в три точки**: основной `Directional` с тенями и тёплым или
   холодным `color`; контровой `Directional` сзади (`from` с отрицательным
   z) слабее и другого оттенка — отделяет героев от фона; практический
   `Point` у источника в кадре (лампа, ёлка, экран) с `range`.
   `ambient` 250–300, чтобы тени были видны.
3. **Глубина**: туман `fog.end` меньше расстояния до края пола (пол 30×30
   и камера на 7.5 м — `end` около 18–22), тогда горизонт растворяется.
   Ставь предметы на трёх планах: передний, герои, задний (стена, окно).
4. **Свечение**: всё, что светится в кадре, — `emissive` больше 1
   (экран 0.3–1.2, лампа 2–3, гирлянда 3–4). Bloom подхватит.
5. Не загромождай центр кадра: там стоят герои и появляются карточки.

### ActorDef

```ron
(
    spawn: (vertical: (-0.6, 0.0, 0.3), landscape: (-1.2, 0.0, 0.0)), // начальная точка
    bubble_height: 1.95,               // где над точкой рисовать реплику
    model: "aleksey",                  // необязательно; с rig — модель со скелетом, без rig — неподвижная модель
    rig: Humanoid(shirt: (0.25, 0.4, 0.8)), // необязательно: блочный человечек со скелетом
    parts: [ /* Object относительно точки актёра или сустава из attach */ ],
    yaw: 180.0,                        // куда смотрит, градусы: 0 — в камеру (+Z), 90 — в +X
    pose: Sit,                         // Stand (по умолчанию) или Sit; точка актёра ниже сиденья на 0.48
)
```

Камера: `(target, direction, distance, fov)`, `fov` — угол по вертикали
(по умолчанию 45). Другие точки съёмки — в `views: { "inside": (vertical: ..., landscape: ...) }`,
начальная выбирается `SCENE_VIEW=inside`. Небо: `look.sky: (top, horizon, ground, sun: (direction, color, size, glow))`,
цвет рассеянного света — `look.ambient_color`. Готовая карта с местами для
сиденья — `assets/scenes/camper.ron` (дом на колёсах у реки).

У актёра должна быть модель, скелет или хотя бы одна часть.

### Скелет `rig: Humanoid(...)`

Если у актёра есть и `rig`, и файл `model` (у Алексея — `aleksey.glb`,
мультяшный персонаж ростом ~1.75 м), двигается модель: её кости названы как
суставы ниже, и движок крутит их позами и жестами. Без файла рисуется
блочный low-poly человечек из коробок ростом ~1.85 м. Суставы: `spine`, `neck`, `shoulder_l`,
`elbow_l`, `shoulder_r`, `elbow_r`, `hip_l`, `knee_l`, `hip_r`, `knee_r`.
Такой актёр дышит, жестикулирует во время реплик, ходит при `MoveTo` и
умеет жесты `Gesture` из сценария.

Поля (все необязательные, цвета sRGB 0..1): `skin`, `shirt`, `pants`,
`shoes`, `hair`. Например: `rig: Humanoid(shirt: (0.75, 0.15, 0.18), hair: (0.1, 0.08, 0.06))`.

Аксессуары крепятся к суставу полем `attach` у части, координаты — от
сустава в осях актёра (Y вверх, лицо смотрит в +Z). У модели `aleksey` от
`neck` (основание шеи, y = 1.12 над полом): верх причёски на `y ≈ 0.58`,
голова шириной 0.46, лицо на `z ≈ 0.21`. Пример колпака:

```ron
parts: [
    (shape: Cylinder(radius: 0.25, height: 0.08), color: (0.97, 0.97, 0.97), position: (0.0, 0.58, 0.0), attach: "neck"),
    (shape: Cone(radius: 0.23, height: 0.46), color: (0.8, 0.1, 0.12), position: (-0.02, 0.84, 0.0), rotation: (0.0, 0.0, -12.0), attach: "neck"),
],
```

Кисть модели — на `y ≈ -0.33` от `elbow_l`/`elbow_r` (например, кружка в руке).
`attach` без `rig` — ошибка проверки. Имена актёров
совпадают с `actors` в сценариях (сейчас `aleksey` и `cube`).

### Разметка `nav` (чтобы по сцене можно было ходить)

Нужна для живого режима (`--play`), MCP и команд `WalkTo`/`Sit` в сценариях.
Всё в осях движка на полу, `(x, z)`:

```ron
nav: (
    walk_circles: [(center: (0.0, -1.5), radius: 9.5)],   // где можно ходить
    walk_rects: [(min: (5.9, -15.0), max: (7.3, -8.0))],
    blocks: [(min: (-6.78, -0.86), max: (-3.42, -0.74))],  // стены, мебель
    circles: [(center: (3.2, -3.0), radius: 0.85)],        // костёр, деревья
    floors: [(area: (min: (-6.7, -3.2), max: (-0.15, -0.8)), height: 0.6)], // пол выше земли
    rooms: [(area: (min: (-6.6, -3.1), max: (-0.2, -0.9)), floor: 0.6, ceiling: 2.9)], // камера не выходит за стены
    seats: { "desk_chair": (at: (-2.25, 0.57, -2.3), yaw: 180.0, stand: (-2.25, -1.85)) },
    points: { "campfire": (2.2, -3.0) },
),
```

`at` у места — точка актёра, когда он сидит (на 0.48 ниже сиденья), `stand`
— откуда подходят. Дверь — просто разрыв между прямоугольниками стены.
Готовый пример — `assets/scenes/camper.ron`.

## Координаты и кадр

- Ось Y вверх, пол на `y = 0`, камера по умолчанию смотрит вдоль −Z,
  `direction` — от точки взгляда к камере.
- Вертикальный кадр 9:16 узкий: при distance 7.5 видна полоса ~4 м шириной и
  ~6 м высотой. Ставь объекты столбиком, по X держись в пределах −1.8..1.8.
- Горизонтальный кадр: при distance 6 видно ~8 м в ширину.
- Карточки (`SpawnCards`) в вертикали встают столбиком над головами в
  `x = 0, y = 2.65..4.9, z = -1`, экран «сцены в сцене» — в `(0, 4.3, -1.5)`.
  Не ставь туда высокие объекты.

## Библиотека моделей

В `assets/models/` лежат модели, собранные скриптами из `tools/models/`
(Blender, без ручной работы):

| Модели | Что |
|---|---|
| `desk`, `monitor`, `keyboard`, `desk_lamp`, `mug`, `plant`, `office_chair`, `bookshelf` | офис |
| `xmas_tree`, `gift_red`, `gift_green`, `gift_blue`, `snowman` | Новый год |
| `prop_*` (8 штук) | предметы свалки идей, подставляются сами |

Персонаж `aleksey` — модель со скелетом (`tools/models/aleksey.py`).
Куб-собеседник модели не имеет и рисуется из `parts`.

Новой модели нет — пиши `model: "<имя>"` с фигурой-заглушкой нужного
размера и предложи сделать модель скриптом `tools/models/<имя>.py` по
образцу соседних (общие функции — `lowpoly.py`, сборка —
`sh tools/models/build.sh <имя>`).

Перед новой сценой посмотри `ls assets/models/` — используй то, что есть,
а для нового предмета пиши `model: "<имя>"` с подходящей фигурой-заглушкой
и скажи, какую модель нужно сделать. Модель экспортируется как glTF binary
(`.glb`), Y вверх.

Масштаб и точку опоры модели подгонять не нужно: по умолчанию (`fit: true`)
модель вписывается в коробку своей `shape` с сохранением пропорций и встаёт
на её низ. Поэтому `shape` у объекта с моделью — это его размер в сцене:
стол `Box(x: 1.6, y: 0.75, z: 0.8)` на `y = 0.375` даст стол 1.6 м шириной,
стоящий на полу, из модели любого масштаба. `fit: false` — модель как есть.
Повернуть модель, если она смотрит не туда, — `rotation: (0.0, 180.0, 0.0)`.

Предметы свалки идей берутся из `prop_<вид>.glb` (`prop_calculator`,
`prop_scroll`, `prop_book`, `prop_alarm_clock`, `prop_board`, `prop_ghost`,
`prop_tapes`, `prop_crate`), иначе собираются из фигур.

Куб-собеседник — оригинальный персонаж. Не заменяй его моделью маскота
бренда (оранжевого персонажа Claude Code, логотипов) и не копируй чужих
персонажей.

## Пример: кафе

```ron
SceneDef(
    name: "cafe",
    background: (0.12, 0.09, 0.08),
    ambient: 280.0,
    look: (
        palette: {
            "floor": "#4A3528",
            "wall": "#3A2C28",
            "wood": "#9A6A44",
            "cream": "#F2EADF",
            "warm": "#FFB466",
            "teal": "#3FA79A",
        },
        fog: (color: "wall", start: 8.0, end: 20.0),
        grading: (temperature: 0.05),
    ),
    lights: [
        Directional(illuminance: 4500.0, from: (3.0, 7.0, 6.0), to: (0.0, 0.0, 0.0), shadows: true, color: (1.0, 0.9, 0.78)),
        Directional(illuminance: 2500.0, from: (-4.0, 5.0, -6.0), to: (0.0, 1.0, 0.0), color: (0.6, 0.75, 1.0)),
        Point(intensity: 80000.0, position: (0.0, 3.2, 0.5), color: (1.0, 0.8, 0.55), range: 10.0),
    ],
    objects: [
        (name: "floor", shape: Plane(width: 30.0, depth: 30.0), color: "floor"),
        (name: "back_wall", shape: Box(x: 12.0, y: 6.0, z: 0.2), color: "wall", position: (0.0, 3.0, -3.0)),
        (name: "pendant_lamp", shape: Cone(radius: 0.25, height: 0.25), color: "warm", emissive: (2.5, 1.7, 0.8), position: (0.0, 3.3, 0.5)),
        (name: "table", model: "cafe_table", shape: Cylinder(radius: 0.45, height: 0.75), color: "wood", position: (0.1, 0.375, 0.6)),
        (name: "cup", model: "coffee_cup", shape: Cylinder(radius: 0.05, height: 0.1), color: "cream", position: (0.2, 0.8, 0.6)),
    ],
    actors: {
        "aleksey": (
            spawn: (vertical: (-0.6, 0.0, 0.3), landscape: (-1.2, 0.0, 0.0)),
            bubble_height: 2.1,
            model: "aleksey",
            rig: Humanoid(shirt: "teal"),
        ),
        "cube": (
            spawn: (vertical: (2.5, 5.5, -2.0), landscape: (4.5, 3.5, -2.0)),
            bubble_height: 0.6,
            model: "glow_cube",
            parts: [
                (shape: Box(x: 0.6, y: 0.6, z: 0.6), color: (0.3, 0.95, 0.85), emissive: (0.4, 2.2, 1.9)),
                (shape: Sphere(radius: 0.07), emissive: (1.0, 1.0, 1.0), position: (-0.12, 0.08, 0.3)),
                (shape: Sphere(radius: 0.07), emissive: (1.0, 1.0, 1.0), position: (0.12, 0.08, 0.3)),
                (shape: Sphere(radius: 0.03), color: (0.0, 0.0, 0.0), position: (-0.12, 0.08, 0.36)),
                (shape: Sphere(radius: 0.03), color: (0.0, 0.0, 0.0), position: (0.12, 0.08, 0.36)),
            ],
        ),
    },
    camera: (
        vertical: (target: (0.0, 2.3, 0.0), direction: (0.0, 0.2, 1.0), distance: 7.5),
        landscape: (target: (0.0, 1.3, 0.0), direction: (0.0, 0.3, 1.0), distance: 6.0),
    ),
)
```

Полные рабочие примеры — `assets/scenes/office.ron` и `assets/scenes/new_year.ron`.

## Проверка и запуск

```bash
cargo run -p scene_core --bin scenario-check -- assets/scenes/<имя>.ron       # проверка сцены
cargo run -p scene_core --bin scenario-check -- assets/scenarios/<ролик>.ron  # сценарий вместе со сценой
cargo run --release -- assets/scenarios/<ролик>.ron                           # посмотреть в окне
SCENE_SHOTS=2,6,10 SCENE_SHOTS_DIR=shots cargo run --release -- assets/scenarios/<ролик>.ron  # кадры для проверки
```

`ok` — сцена корректна; строка «нет моделей» — не ошибка, будут заглушки.
Чтобы посмотреть сцену, нужен сценарий с `scene: "<имя>"`: скопируй
`assets/scenarios/camper_preview.ron` (сюжета нет, только реплики) и поменяй `scene`.
