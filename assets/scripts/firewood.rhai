// За дровами: два актёра играют одновременно, а команды одного актёра
// встают в очередь и идут друг за другом.
// Показывает: очередь, wait_idle, wait_all, wait(say(...)), look_at, gesture.

follow("aleksey");
say("cube", "Костёр гаснет. Сходим за дровами?", 2.5);
wait(2.5);
say("aleksey", "Пошли.", 1.5);

// Алексей встаёт и идёт к поленнице, куб летит следом — одновременно.
walk("aleksey", "firewood");
walk("cube", "firewood");
wait_idle("aleksey");                  // ждём, пока Алексей дойдёт

look_at("aleksey", "cube");
gesture("aleksey", "Point");
wait(say("aleksey", "Бери вон те, сухие.", 2.0));   // say возвращает, сколько секунд реплика

// Обратно: три команды Алексея встанут в очередь.
sit("aleksey", "fire_bench_left");     // дойти и сесть
mood("aleksey", "Happy");              // после того как сядет
gesture("aleksey", "Stretch");
sit("cube", "fire_bench_right");
wait_all();                            // ждём всех актёров

cut("fire");
say("cube", "Тепло!", 2.0);
