// Первая проба вдвоём. Claude сам садится в правое кресло и ждёт.
// Тебе: сесть (E рядом с креслом), нажать R и говорить по подсказкам.
// Claude отвечает, когда ты замолчал, а после последней реплики
// останавливает запись. Нажмёшь R ещё раз — новый дубль.
//
//   cargo run --release -- --play studio --script assets/scripts/first_clip.rhai

fn phase() { state().clip_camera.phase }

// Тебе подсказка, Claude — ответ, когда ты договорил.
// Возвращает false, если запись остановили.
fn answer(hint, text, read) {
    cam_hint(hint);
    say_after("cube", text, read);
    wait(0.3);
    while state().actors.filter(|a| a.name == "cube")[0].busy_for > 0.0 {
        if phase() != "recording" { return false; }
        wait(0.1);
    }
    true
}

sit("cube", "chair_right");
cam_aim("both");

loop {
    cam_hint("садись рядом (E у кресла), потом R — запись");
    while phase() != "recording" { wait(0.2); }

    let ok = answer(
        "«Привет! Мы с Клодом строим свой мир про жизнь в доме на колёсах»",
        "Привет! Я Claude, помогаю строить этот мир.",
        "Привет! Я Клод, помогаю строить этот мир.");
    if ok {
        ok = answer(
            "«Пока тут почти ничего нет: поляна, костёр и наш дом»",
            "Зато уже есть камера. Она снимает нас прямо сейчас.",
            "Зато уже есть камера. Она снимает нас прямо сейчас.");
    }
    if ok {
        ok = answer(
            "«Будем показывать, как мир растёт»",
            "Подписывайся. Дальше покажем, что построили.",
            "Подписывайся. Дальше покажем, что построили.");
    }
    cam_hint("");
    if ok {
        gesture("aleksey", "Wave");
        wait(1.2);
        if phase() == "recording" { print(rec_stop()); }
    }
    while phase() != "idle" { wait(0.2); }
    wait(1.0);
}
