// Экскурсия по карте: камера обходит все точки съёмки сцены.
// Показывает: state() — состояние сцены, цикл for, cut, wait, print.
//
//   cargo run --release -- --play camper --script assets/scripts/tour.rhai
// или открой файл в панели (Tab) и нажми «Играть».

let views = state()["views"];          // имена точек съёмки из сцены
print(`точек съёмки: ${views.len()}`);

say("cube", "Покажу тебе нашу карту!", 2.5);
wait(2.5);

for v in views {
    print(`камера: ${v}`);             // print пишет в панель
    cut(v);                            // сразу переключить камеру
    wait(2.5);
}

follow("aleksey");                     // камера снова за Алексеем
say("cube", "Вот и вся карта.", 2.0);
