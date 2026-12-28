//! Страховка прогулки: журнал, сторож и лёгкий режим `--safe`.
//!
//! Видеокарта, которой дали непосильную работу, на Mac может подвесить весь
//! экран. Сторож закрывает игру сам, если кадры встали, а журнал пишется на
//! диск сразу, поэтому после перезагрузки видно, на чём всё остановилось.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::anti_alias::smaa::Smaa;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::PrimaryWindow;
use dusk_walk::view::WalkCamera;
use dusk_walk::WalkReady;
use scene_core::SceneDef;

/// Журнал последнего запуска.
pub const LOG: &str = "out/walk-log.txt";
/// Кадров в секунду в лёгком режиме, не больше.
const SAFE_FPS: f64 = 30.0;

/// Когда пора закрываться: `(пока грузится, когда идёт)`, секунд без кадра.
const STUCK: (f32, f32) = (40.0, 8.0);
/// Меньше стольких кадров за [`STUCK`]`.1` секунд — тоже зависла.
const FEW: u64 = 6;
/// Доля памяти компьютера, больше которой игре не дают.
const MEMORY: f32 = 0.6;

/// Что видит сторож. Кадры считает игра, судит отдельный поток.
#[derive(Resource, Clone, Default)]
struct Pulse(Arc<Beat>);

#[derive(Default)]
struct Beat {
    frames: AtomicU64,
    ready: AtomicBool,
    /// Окно перед глазами: свёрнутую игру система сама придерживает.
    awake: AtomicBool,
}

/// Правило сторожа, отдельно от часов: `quiet` — секунд без единого кадра,
/// `lately` — кадров за последние [`STUCK`]`.1` секунд, если столько прошло.
fn verdict(ready: bool, awake: bool, quiet: f32, lately: Option<u64>) -> Option<&'static str> {
    if !awake {
        return None;
    }
    if quiet > if ready { STUCK.1 } else { STUCK.0 } {
        return Some("кадры остановились");
    }
    (ready && lately.is_some_and(|n| n < FEW)).then_some("кадры идут слишком медленно")
}

struct Log(Option<std::fs::File>, Instant);

impl Log {
    fn new() -> Self {
        let _ = std::fs::create_dir_all("out");
        Self(std::fs::File::create(LOG).ok(), Instant::now())
    }

    /// Строка сразу ложится на диск: зависший компьютер её не потеряет.
    fn line(&mut self, text: &str) {
        let t = self.1.elapsed().as_secs_f32();
        if let Some(f) = &mut self.0 {
            let _ = writeln!(f, "{t:7.1} с  {text}");
            let _ = f.sync_all();
        }
    }
}

fn ask(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Сколько занимает игра, МБ.
fn used() -> Option<u64> {
    Some(ask("ps", &["-o", "rss=", "-p", &std::process::id().to_string()])?.parse::<u64>().ok()? / 1024)
}

/// Сколько памяти в компьютере, МБ.
fn total() -> Option<u64> {
    if cfg!(target_os = "macos") {
        return Some(ask("sysctl", &["-n", "hw.memsize"])?.parse::<u64>().ok()? >> 20);
    }
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    Some(info.lines().next()?.split_whitespace().nth(1)?.parse::<u64>().ok()? / 1024)
}

fn watch(beat: Arc<Beat>, safe: bool) {
    let mut log = Log::new();
    let total = total();
    log.line(&format!("запуск, режим {}, память компьютера {} МБ", if safe { "лёгкий" } else { "обычный" }, total.unwrap_or(0)));
    let (mut seen, mut last) = (0, Instant::now());
    let mut past: std::collections::VecDeque<(Instant, u64)> = default();
    let (mut ready, mut tick) = (false, 0u32);
    loop {
        std::thread::sleep(Duration::from_secs(1));
        tick += 1;
        let now = Instant::now();
        let (n, awake) = (beat.frames.load(Relaxed), beat.awake.load(Relaxed));
        if n != seen || !awake {
            (seen, last) = (n, now);
        }
        if !ready && beat.ready.load(Relaxed) {
            ready = true;
            log.line(&format!("мир готов, кадр {n}"));
        }
        if !ready || !awake {
            past.clear();
        }
        past.push_back((now, n));
        let window = Duration::from_secs_f32(STUCK.1);
        while past.len() > 1 && now - past[1].0 >= window {
            past.pop_front();
        }
        let lately = (now - past[0].0 >= window).then(|| n - past[0].1);
        let mut why = verdict(ready, awake, (now - last).as_secs_f32(), lately).map(str::to_string);
        if tick % 5 == 0 || why.is_some() {
            let mb = used();
            let speed = lately.map(|k| format!(", {:.0} кадров/с", k as f32 / STUCK.1)).unwrap_or_default();
            log.line(&format!("кадр {n}, память {} МБ{speed}", mb.unwrap_or(0)));
            if let (Some(mb), Some(all)) = (mb, total)
                && mb as f32 > all as f32 * MEMORY
            {
                why = Some(format!("занято {mb} МБ из {all}"));
            }
        }
        if let Some(why) = why {
            log.line(&format!("закрываю игру: {why}"));
            eprintln!("\nИгра закрылась сама, чтобы не подвесить компьютер: {why}.\nЖурнал: {LOG}. Лёгкий режим: cargo run --release -- --walk --safe");
            // не `exit`: он ждал бы зависшую видеокарту
            std::process::abort();
        }
    }
}

/// Журнал и сторож, а с `safe` ещё и лёгкая картинка.
pub struct GuardPlugin {
    pub safe: bool,
}

impl Plugin for GuardPlugin {
    fn build(&self, app: &mut App) {
        let pulse = Pulse::default();
        pulse.0.awake.store(true, Relaxed);
        let (beat, safe) = (pulse.0.clone(), self.safe);
        std::thread::spawn(move || watch(beat, safe));
        app.insert_resource(pulse).add_systems(Startup, hello).add_systems(Last, alive);
        if self.safe {
            app.insert_resource(DirectionalLightShadowMap { size: 2048 })
                .add_systems(PostStartup, plain_camera)
                .add_systems(PostUpdate, (short_shadows, no_lamp_shadows))
                .add_systems(Last, hold_fps.after(alive));
        }
    }
}

fn hello(info: Option<Res<RenderAdapterInfo>>, window: Query<&Window, With<PrimaryWindow>>) {
    if let (Some(i), Ok(w)) = (info, window.single()) {
        println!("Видеокарта: {} ({:?}), кадр {}x{}", i.name, i.backend, w.physical_width(), w.physical_height());
    }
}

fn alive(pulse: Res<Pulse>, ready: Res<WalkReady>, window: Query<&Window, With<PrimaryWindow>>) {
    pulse.0.frames.fetch_add(1, Relaxed);
    pulse.0.ready.store(ready.0, Relaxed);
    pulse.0.awake.store(window.single().is_ok_and(|w| w.focused), Relaxed);
}

/// Без затенения в углах: оно пересчитывает каждую точку экрана.
pub fn plain(def: &mut SceneDef) {
    def.look.ao = false;
}

/// Сглаживание одним проходом вместо четырёх точек на каждую.
fn plain_camera(mut commands: Commands, cams: Query<Entity, With<WalkCamera>>) {
    for e in &cams {
        commands.entity(e).insert((Msaa::Off, Smaa::default()));
    }
}

/// Тени солнца только вблизи: мир рисуется для них дважды, а не четыре раза.
fn short_shadows(mut suns: Query<&mut CascadeShadowConfig, Changed<CascadeShadowConfig>>) {
    for mut c in &mut suns {
        if c.bounds.len() > 2 {
            *c = CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: 16.0, maximum_distance: 90.0, ..default() }.build();
        }
    }
}

/// Лампы светят, но теней не дают: каждая тень — ещё шесть видов мира.
fn no_lamp_shadows(mut lamps: Query<&mut PointLight, Added<PointLight>>) {
    for mut l in &mut lamps {
        l.shadow_maps_enabled = false;
    }
}

fn hold_fps(mut next: Local<Option<Instant>>) {
    let step = Duration::from_secs_f64(1.0 / SAFE_FPS);
    let now = Instant::now();
    let due = next.unwrap_or(now);
    if due > now {
        std::thread::sleep(due - now);
    }
    *next = Some(due.max(now) + step);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_only_a_stuck_game() {
        // грузится: кадры могут встать надолго
        assert_eq!(verdict(false, true, 30.0, None), None);
        assert!(verdict(false, true, 41.0, None).is_some());
        // идёт
        assert_eq!(verdict(true, true, 1.0, Some(200)), None);
        assert!(verdict(true, true, 9.0, Some(0)).is_some());
        assert!(verdict(true, true, 1.5, Some(4)).is_some());
        // свёрнута: не трогать
        assert_eq!(verdict(true, false, 600.0, Some(0)), None);
    }
}
