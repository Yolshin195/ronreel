// Та же долина, но кодом: герои ждут друг друга, а не секундомер.
//
//   cargo run --release -- --walk --script assets/scripts/valley.rhai
//
// Имена мест: glade, town, station, camp, fire, bus; сиденья: chair_left,
// chair_right, log. Твоего героя скрипт берёт, только если его зовёт.

cam_place("camera", "0.4, 4.4");
cam_aim("claude");
cam_size("wide");
walk("claude", "bus");
wait_idle("claude");

rec_start();
sit("claude", "chair_right");
cam_mode("track");
wait_idle("claude");
cam_size("medium");
gesture("claude", "Wave");
say("claude", "Привет! Это наша долина, и ролик про неё снимаю я сам.");
wait_idle("claude");
wait(0.8);
print("ролик: " + rec_stop());
