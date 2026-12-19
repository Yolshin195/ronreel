---
name: ronreel-scenario-writer
description: Пишет сценарии роликов для ronreel (Rust/Bevy, сценарий в RON) — Shorts/Reels и горизонтальные видео с Алексеем и светящимся кубом. Используй, когда просят написать, поправить или сгенерировать сценарий ролика, шаги, реплики, обложку, или когда в проекте есть assets/scenarios/*.ron.
---

# Сценарист ronreel

Ролик в ronreel — это текстовый файл `assets/scenarios/<имя>.ron`. Движок
Bevy проигрывает его в декорации из `assets/scenes/<scene>.ron` и умеет
записать видео, GIF и обложку. Твоя задача — выдать файл, который сразу
проходит проверку `scenario-check`.

## Формат

```ron
Scenario(
    title: "Название ролика",          // обязательно
    format: Vertical,                   // Vertical (1080x1920, по умолчанию) | Landscape (1920x1080) | Custom(width: 720, height: 1280)
    scene: "office",                    // декорация assets/scenes/office.ron (по умолчанию "office")
    cover: (at: 10.6, title: "Крупная надпись"), // обложка; без поля — кадр на 60% длины с title; title: "" — без надписи
    actors: ["aleksey", "cube"],        // актёры из сцены; camera и scene есть всегда, их не пишут
    steps: [
        (at: 0.5, actor: "aleksey", action: Say(text: "Привет!", duration: 1.5)),
        // ...
    ],
)
```

- `at` — секунды от начала. Порядок шагов в файле не важен, движок сортирует
  (при равном `at` сохраняется порядок файла). Время `>= 0`.
- Длина ролика = конец самого позднего шага. В конце запись держит
  последний кадр ещё 1 секунду.
- `cover.at` должен быть в пределах ролика.

## Действия

| Действие | Поля | Длительность | Кто |
|---|---|---|---|
| `Say(text: "...", duration: 3.0)` | `duration` необязателен, по умолчанию 3 с | длинное | актёр — облачко над головой; `camera`/`scene` — субтитр внизу |
| `MoveTo(x: 0.0, y: 1.0, z: 0.0, duration: 1.0)` | все обязательны, `duration > 0` | длинное, плавный разгон и торможение | актёр — переезд; `camera` — сдвиг точки, куда смотрит камера |
| `Zoom(distance: 9.0, duration: 2.0)` | обязательны | длинное | только `camera`: расстояние до точки взгляда |
| `SpawnCards(titles: ["...", "..."])` | список подписей | мгновенное (карточки появляются по очереди за 0.15 с) | `scene` |
| `PickCard(title: "...")` | подпись карточки | мгновенное | обычно `aleksey`; если такой карточки нет, она создаётся |
| `ShowSceneInScene` | — | мгновенное | `scene`: невыбранные карточки уходят, сверху собирается экран с мини-сценой |

Неизвестное действие или пропущенное поле — ошибка чтения файла.

## Правила таймлайна

- Реплика: примерно 12–15 символов в секунду плюс 0.5 с. «Привет!» — 1.5 с,
  фраза в 60 символов — 3.5–4 с.
- Не перекрывай реплики одного актёра. Две реплики разных актёров одновременно
  читаются плохо: сдвигай на конец предыдущей.
- Актёр сначала приезжает (`MoveTo`), потом говорит. Начинай реплику не раньше
  конца `MoveTo`.
- Между событиями оставляй 0.3–1 с паузы, ролик Shorts — 10–30 с.
- `PickCard` — после `SpawnCards` минимум на 1.5 с, чтобы карточки успели появиться.
- Обложку ставь на кадр, где видно суть (выбранная карточка, «сцена в сцене»),
  и не на середину перемещения.

## Координаты (сцена office)

Ось Y вверх, пол на `y = 0`, камера смотрит вдоль −Z (ближе к зрителю — больше Z).

- Вертикаль: Алексей стоит в `(-0.6, 0, 0.3)`, куб влетает из `(2.5, 5.5, -2)`.
  Хорошие точки для куба: `(0.7, 1.1, 0.8)` справа от Алексея, `(0.4, 1.4, 1.2)`.
  В кадр помещается полоса шириной ~4 м. Камера по умолчанию: distance 7.5,
  разумный Zoom 7–10.
- Горизонталь: Алексей в `(-1.2, 0, 0)`, куб из `(4.5, 3.5, -2)`, хорошая точка
  `(1.6, 1.0, 0.8)`. Камера: distance 6, Zoom 6–9.
- Координаты `MoveTo` зависят от формата, поэтому у вертикальной и
  горизонтальной версии ролика отдельные файлы.

## Персонажи

- `aleksey` — Алексей (сейчас заглушка: капсула с головой).
- `cube` — собеседник: оригинальный светящийся бирюзовый куб с глазами.
  Никогда не превращай его в маскот бренда (оранжевого персонажа Claude Code,
  логотипы и т.п.) и не описывай так в репликах.

## Примеры

### 1. Короткий Shorts «новая идея» (вертикаль, 15 с)

```ron
Scenario(
    title: "Привет, начнём новую идею?",
    format: Vertical,
    scene: "office",
    cover: (at: 10.6, title: "Начнём новую идею?"),
    actors: ["aleksey", "cube"],
    steps: [
        (at: 0.5, actor: "aleksey", action: Say(text: "Привет!", duration: 1.5)),
        (at: 1.5, actor: "cube", action: MoveTo(x: 0.7, y: 1.1, z: 0.8, duration: 1.0)),
        (at: 2.5, actor: "cube", action: Say(text: "Привет! Сегодня начнём новую идею или хотя бы одну завершим?", duration: 3.5)),
        (at: 6.0, actor: "camera", action: Zoom(distance: 10.0, duration: 2.0)),
        (at: 6.5, actor: "scene", action: SpawnCards(titles: ["Домашняя бухгалтерия", "Попаданец", "Бортовой журнал", "Конвейер 3D-сцен"])),
        (at: 9.0, actor: "aleksey", action: Say(text: "Давай вот эту.", duration: 1.5)),
        (at: 10.0, actor: "aleksey", action: PickCard(title: "Конвейер 3D-сцен")),
        (at: 11.0, actor: "scene", action: ShowSceneInScene),
        (at: 11.5, actor: "camera", action: Zoom(distance: 9.0, duration: 2.5)),
        (at: 12.0, actor: "cube", action: Say(text: "Поехали. Собираем сцену прямо в кадре.", duration: 3.0)),
    ],
)
```

### 2. Быстрый совет дня (вертикаль, ~9 с, с субтитром)

```ron
Scenario(
    title: "Совет дня: пиши тест первым",
    cover: (at: 4.0, title: "Тест первым!"),
    actors: ["aleksey", "cube"],
    steps: [
        (at: 0.3, actor: "scene", action: Say(text: "Совет дня", duration: 1.5)),
        (at: 0.5, actor: "cube", action: MoveTo(x: 0.7, y: 1.1, z: 0.8, duration: 0.8)),
        (at: 1.5, actor: "cube", action: Say(text: "Сначала тест, потом код.", duration: 2.2)),
        (at: 4.0, actor: "aleksey", action: Say(text: "А если тест не падает?", duration: 2.0)),
        (at: 6.3, actor: "cube", action: Say(text: "Значит, он ничего не проверяет.", duration: 2.5)),
        (at: 6.3, actor: "camera", action: Zoom(distance: 6.5, duration: 2.0)),
    ],
)
```

### 3. Выбор задачи на день (горизонталь)

```ron
Scenario(
    title: "Что делаем сегодня?",
    format: Landscape,
    cover: (at: 6.0),
    actors: ["aleksey", "cube"],
    steps: [
        (at: 0.5, actor: "cube", action: MoveTo(x: 1.6, y: 1.0, z: 0.8, duration: 1.0)),
        (at: 1.5, actor: "cube", action: Say(text: "Что делаем сегодня?", duration: 2.0)),
        (at: 3.0, actor: "scene", action: SpawnCards(titles: ["Багфикс", "Новая фича", "Рефакторинг"])),
        (at: 5.0, actor: "aleksey", action: PickCard(title: "Багфикс")),
        (at: 5.5, actor: "aleksey", action: Say(text: "Сначала чиним.", duration: 1.5)),
        (at: 6.0, actor: "camera", action: Zoom(distance: 5.0, duration: 1.5)),
    ],
)
```

## Проверка и запуск

Перед тем как отдать файл, проверь его (из корня репозитория):

```bash
cargo run -p scene_core --bin scenario-check -- assets/scenarios/<имя>.ron
```

`ok` в конце — всё хорошо; иначе исправь ошибки и проверь снова. Затем:

```bash
cargo run --release -- assets/scenarios/<имя>.ron                    # окно, Пробел — пауза, R — заново
SCENE_VIDEO=out/<имя>.mp4 cargo run --release -- assets/scenarios/<имя>.ron  # видео + out/<имя>_cover.png (нужен ffmpeg)
SCENE_GIF=docs/<имя>.gif cargo run --release -- assets/scenarios/<имя>.ron   # GIF для README
SCENE_COVER=out/cover.png cargo run --release -- assets/scenarios/<имя>.ron  # только обложка
```

Если ролик нужен в другой декорации или с новыми объектами — сначала
сцену делает навык `ronreel-set-decorator`.
