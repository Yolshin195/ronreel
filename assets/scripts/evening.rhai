// Вечер у костра: пример сценки для живого режима.
//   cargo run --release -- --play camper --script assets/scripts/evening.rhai
// Тот же код можно прислать через MCP-инструмент run_script.
// Команды одного актёра встают в очередь, актёры играют одновременно;
// wait / wait_idle / wait_all синхронизируют их.

follow("aleksey");
sit("aleksey", "desk_chair");          // заходит в дом и садится за стол
walk("cube", "workbench");             // куб летит к верстаку с ESP32
wait_idle("aleksey");

say("cube", "Ты уже четыре часа за компом. Может, перерыв?", 3.0);
wait(3.0);
gesture("aleksey", "Stretch");
say("aleksey", "Ох... устал.", 2.0);
wait_idle("aleksey");

cut("door");                           // точка съёмки из views сцены
sit("aleksey", "fire_bench_left");     // встаёт, выходит через дверь, садится у костра
sit("cube", "fire_bench_right");
wait_idle("aleksey");

cut("fire");
mood("aleksey", "Happy");
say("aleksey", "Хорошо, мы сегодня вместе поработали.", 3.2);
wait(3.4);
look_at("cube", "aleksey");
say("cube", "Отличный день!", 2.2);
gesture("aleksey", "Nod");
wait_all();
follow("aleksey");                     // камера снова за спиной — можно гулять
print("сценка сыграна");
