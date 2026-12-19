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
    ambient: 400.0,                        // рассеянный свет (по умолчанию 400)
    lights: [
        Directional(illuminance: 6000.0, from: (4.0, 8.0, 5.0), to: (0.0, 0.0, 0.0), shadows: true),
        Point(intensity: 100000.0, position: (0.0, 3.0, 2.0), color: (1.0, 0.9, 0.8)),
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
    color: (0.55, 0.4, 0.3),           // sRGB 0..1, по умолчанию белый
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

### ActorDef

```ron
(
    spawn: (vertical: (-0.6, 0.0, 0.3), landscape: (-1.2, 0.0, 0.0)), // начальная точка
    bubble_height: 2.1,                // где над точкой рисовать реплику
    model: "aleksey",                  // необязательно; если файл есть, скелет и parts не рисуются
    rig: Humanoid(shirt: (0.25, 0.4, 0.8)), // необязательно: блочный человечек со скелетом
    parts: [ /* Object относительно точки актёра или сустава из attach */ ],
)
```

У актёра должна быть модель, скелет или хотя бы одна часть.

### Скелет `rig: Humanoid(...)`

Блочный low-poly человечек ростом ~1.85 м, собирается кодом (без Blender):
таз, корпус, голова с волосами и глазами, руки (рукав, предплечье, кисть),
ноги (бедро, голень, ботинок). Суставы: `spine`, `neck`, `shoulder_l`,
`elbow_l`, `shoulder_r`, `elbow_r`, `hip_l`, `knee_l`, `hip_r`, `knee_r`.
Такой актёр дышит, жестикулирует во время реплик, ходит при `MoveTo` и
умеет жесты `Gesture` из сценария.

Поля (все необязательные, цвета sRGB 0..1): `skin`, `shirt`, `pants`,
`shoes`, `hair`. Например: `rig: Humanoid(shirt: (0.75, 0.15, 0.18), hair: (0.1, 0.08, 0.06))`.

Аксессуары крепятся к суставу полем `attach` у части, координаты — от
сустава. От `neck`: верх головы на `y ≈ 0.41`, лицо смотрит в +Z
(`z ≈ 0.14`). Пример колпака:

```ron
parts: [
    (shape: Cylinder(radius: 0.2, height: 0.07), color: (0.97, 0.97, 0.97), position: (0.0, 0.43, 0.0), attach: "neck"),
    (shape: Cone(radius: 0.18, height: 0.38), color: (0.8, 0.1, 0.12), position: (0.0, 0.64, 0.0), rotation: (0.0, 0.0, -12.0), attach: "neck"),
],
```

Кисть — на `y ≈ -0.31` от `elbow_l`/`elbow_r` (например, кружка в руке).
`attach` без `rig` — ошибка проверки. Имена актёров
совпадают с `actors` в сценариях (сейчас `aleksey` и `cube`).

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

`assets/models/` сейчас пустая. Сцена office ссылается на модели, которых
ещё нет, и рисует заглушки:

| Модель | Где | Заглушка |
|---|---|---|
| `aleksey` | актёр aleksey | блочный человечек `rig: Humanoid` |
| `glow_cube` | актёр cube | светящийся бирюзовый куб 0.6 м с глазами |

Перед новой сценой посмотри `ls assets/models/` — используй то, что есть,
а для нового предмета пиши `model: "<имя>"` с подходящей фигурой-заглушкой
и скажи, какую модель нужно сделать. Модель экспортируется как glTF binary
(`.glb`), 1 единица = 1 метр, Y вверх, точка опоры — низ по центру.

Куб-собеседник — оригинальный персонаж. Не заменяй его моделью маскота
бренда (оранжевого персонажа Claude Code, логотипов) и не копируй чужих
персонажей.

## Пример: кафе

```ron
SceneDef(
    name: "cafe",
    background: (0.12, 0.09, 0.08),
    ambient: 300.0,
    lights: [
        Directional(illuminance: 4000.0, from: (3.0, 7.0, 6.0), to: (0.0, 0.0, 0.0), shadows: true),
        Point(intensity: 80000.0, position: (0.0, 3.2, 0.5), color: (1.0, 0.85, 0.6)),
    ],
    objects: [
        (name: "floor", shape: Plane(width: 30.0, depth: 30.0), color: (0.3, 0.22, 0.16)),
        (name: "back_wall", shape: Box(x: 12.0, y: 6.0, z: 0.2), color: (0.45, 0.35, 0.3), position: (0.0, 3.0, -3.0)),
        (name: "table", model: "cafe_table", shape: Cylinder(radius: 0.45, height: 0.75), color: (0.6, 0.45, 0.3), position: (0.1, 0.375, 0.6)),
        (name: "cup", model: "coffee_cup", shape: Cylinder(radius: 0.05, height: 0.1), color: (0.95, 0.95, 0.95), position: (0.2, 0.8, 0.6)),
    ],
    actors: {
        "aleksey": (
            spawn: (vertical: (-0.6, 0.0, 0.3), landscape: (-1.2, 0.0, 0.0)),
            bubble_height: 2.1,
            model: "aleksey",
            rig: Humanoid(shirt: (0.45, 0.3, 0.2)),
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
`assets/scenarios/first.ron` и поменяй `scene`.
