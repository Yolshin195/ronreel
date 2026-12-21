// Прогулка к реке: свои функции, условия и данные из state().
// Показывает: fn, if, поиск по state(), shot — плавный проезд камеры.

// Своя команда: сказать и дождаться конца реплики.
fn talk(who, text) {
    wait(say(who, text, 2.4));
}

// Где сейчас Алексей? state() — то же, что get_state у MCP.
let me = #{};
for a in state()["actors"] {
    if a["name"] == "aleksey" { me = a; }
}
print(`Алексей: ${me["position"]}, в доме: ${me["inside_rv"]}`);
if me["inside_rv"] {
    talk("aleksey", "Выйду из дома.");
}

follow("aleksey");
walk("aleksey", "dock_end");           // путь в обход костра и мебели строит ядро
walk("cube", "river_view");
wait_idle("aleksey");

// Камера медленно отъезжает за спину, над рекой.
shot([6.6, 1.0, -14.4], [0.25, 0.35, 1.0], 6.0, 3.0);
look_at("cube", "aleksey");
talk("cube", "Тихо тут.");
talk("aleksey", "Ага. Хорошо, что мы сюда приехали.");

// Сколько мест на карте свободно?
let free = 0;
for s in state()["seats"] {
    if type_of(s["occupied_by"]) == "()" { free += 1; }
}
print(`свободных мест: ${free}`);

mood("aleksey", "Happy");
gesture("aleksey", "Wave");
wait_idle("aleksey");
follow("aleksey");
