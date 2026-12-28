//! Страховка прогулки: журнал, сторож и два лёгких режима.
//!
//! 28 декабря 2026 игра подвесила видеокарту Mac (M3 Pro, macOS 27.2), экранная
//! система её не дождалась, и компьютер перезагрузился. Закрыть игру в такой
//! момент мало: драйвер ждёт уже отданную работу. Поэтому лёгкие режимы
//!
//! * не дают видеокарте считать: ни отбора сеток, ни косвенных команд, ни
//!   раскладки ламп (всё это делает процессор), остаётся обычное рисование;
//! * отдают следующий кадр, только когда готов прошлый ([`one_at_a_time`]);
//! * рисуют точка в точку и не больше 30 кадров в секунду.
//!
//! `--small` ещё и берёт вместо долины одну стоянку без теней, показывает её по
//! квадрату и сам закрывается через минуту. Журнал ложится на диск сразу и
//! переживает зависание.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::anti_alias::smaa::Smaa;
use bevy::asset::AssetTrackingSystems;
use bevy::light::cluster::GlobalClusterSettings;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;
use bevy::render::render_resource::PollType;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use bevy::render::batching::gpu_preprocessing::{GpuPreprocessingMode, GpuPreprocessingSupport};
use bevy::render::{init_gpu_resource, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::window::PrimaryWindow;
use dusk_walk::view::WalkCamera;
use dusk_walk::{WalkDef, WalkReady};
use dusk_world::{Chunk, Piecewise, WorldReady};
use scene_core::SceneDef;

/// Насколько легче обычного.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    Full,
    /// Вся долина, но простыми средствами: `--safe`.
    Safe,
    /// Одна стоянка на минуту, для первого запуска на новом компьютере: `--small`.
    Small,
}

impl Light {
    /// Без затенения в углах: оно пересчитывает каждую точку экрана.
    pub fn plain(self, def: &mut SceneDef) {
        if self != Light::Full {
            def.look.ao = false;
        }
        if self == Light::Small {
            def.look.bloom = None;
        }
    }
}

const NO_COMPUTE: GpuPreprocessingSupport = GpuPreprocessingSupport { max_supported_mode: GpuPreprocessingMode::None };

/// Кусок для `--small`: стоянка и дорога рядом.
const PIECE: Piecewise = Piecewise { at: Vec3::new(14.0, -43.7, -205.0), radius: 80.0 };
/// Сколько длится `--small`, с.
const SMALL_TIME: f32 = 60.0;
/// Дольше видеокарта над кадром думать не должна: больше ей ничего не дадим, с.
const GPU_WAIT: f32 = 2.0;

/// Журнал последнего запуска.
pub const LOG: &str = "out/walk-log.txt";
/// Кадров в секунду в лёгком режиме, не больше.
const SAFE_FPS: f64 = 30.0;

/// Когда пора закрываться: `(пока грузится, когда идёт)`, секунд без кадра.
const STUCK: (f32, f32) = (20.0, 6.0);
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
    /// Сколько видеокарта делала прошлый кадр и худший, мкс.
    gpu: AtomicU64,
    worst: AtomicU64,
    /// Квадратов уже на экране.
    shown: AtomicU64,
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

/// Начало журнала, общее для всех, кто в него пишет.
static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

struct Log(Option<std::fs::File>);

impl Log {
    fn new() -> Self {
        let _ = std::fs::create_dir_all("out");
        let _ = std::fs::remove_file(LOG);
        Self::more()
    }

    /// Дописать в тот же журнал из другого места.
    fn more() -> Self {
        Self(std::fs::File::options().append(true).create(true).open(LOG).ok())
    }

    /// Строка сразу ложится на диск: зависший компьютер её не потеряет.
    fn line(&mut self, text: &str) {
        let t = START.elapsed().as_secs_f32();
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

fn watch(beat: Arc<Beat>, light: Light) {
    let mut log = Log::new();
    let total = total();
    log.line(&format!("запуск, режим {light:?}, память компьютера {} МБ", total.unwrap_or(0)));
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
        if tick % if light == Light::Small { 1 } else { 5 } == 0 || why.is_some() {
            let mb = used();
            let speed = lately.map(|k| format!(", {:.0} кадров/с", k as f32 / STUCK.1)).unwrap_or_default();
            let gpu = match light {
                Light::Full => String::new(),
                _ => format!(", видеокарта {} мс, худший {} мс", beat.gpu.load(Relaxed) / 1000, beat.worst.load(Relaxed) / 1000),
            };
            let shown = if light == Light::Small { format!(", квадратов {}", beat.shown.load(Relaxed)) } else { String::new() };
            log.line(&format!("кадр {n}, память {} МБ{speed}{gpu}{shown}", mb.unwrap_or(0)));
            if let (Some(mb), Some(all)) = (mb, total)
                && mb as f32 > all as f32 * MEMORY
            {
                why = Some(format!("занято {mb} МБ из {all}"));
            }
        }
        if let Some(why) = why {
            log.line(&format!("закрываю игру: {why}"));
            eprintln!("\nИгра закрылась сама, чтобы не подвесить компьютер: {why}.\nЖурнал: {LOG}. Осторожный запуск: cargo run --release -- --walk --small");
            // не `exit`: он ждал бы зависшую видеокарту
            std::process::abort();
        }
    }
}

/// Журнал и сторож, а в лёгких режимах ещё и простая картинка.
pub struct GuardPlugin {
    pub light: Light,
}

impl Plugin for GuardPlugin {
    fn build(&self, app: &mut App) {
        let pulse = Pulse::default();
        pulse.0.awake.store(true, Relaxed);
        let (beat, light) = (pulse.0.clone(), self.light);
        std::thread::spawn(move || watch(beat, light));
        app.insert_resource(pulse.clone()).add_systems(Startup, hello).add_systems(Last, alive);
        if light == Light::Full {
            return;
        }
        app.insert_resource(DirectionalLightShadowMap { size: 2048 })
            .add_systems(PostStartup, plain_camera)
            .add_systems(PostUpdate, (short_shadows, no_lamp_shadows))
            .add_systems(Last, hold_fps.after(alive));
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            // Bevy сам обходится процессором там, где видеокарта считать не умеет:
            // скажем, что эта не умеет
            r.insert_resource(NO_COMPUTE)
                .add_systems(RenderStartup, (|mut c: Commands| c.insert_resource(NO_COMPUTE)).after(init_gpu_resource::<GpuPreprocessingSupport>));
            r.insert_resource(pulse).add_systems(Render, one_at_a_time.after(RenderSystems::Render).before(RenderSystems::Cleanup));
        }
        if light == Light::Small {
            app.insert_resource(PIECE)
                .add_systems(PreUpdate, only_piece.after(AssetTrackingSystems))
                .add_systems(Update, (hide_chunks, show_chunks, no_sun_shadows))
                .add_systems(Last, enough);
        }
    }

    fn finish(&self, app: &mut App) {
        // какая лампа куда светит, раскладывает процессор
        if self.light != Light::Full
            && let Some(mut s) = app.world_mut().get_resource_mut::<GlobalClusterSettings>()
        {
            s.gpu_clustering = None;
        }
    }
}

/// Программная видеокарта (проверки без экрана) медленная, но не виснет.
fn software(info: &RenderAdapterInfo) -> bool {
    format!("{:?}", info.device_type) == "Cpu"
}

/// Следующий кадр уйдёт на видеокарту, когда она закончит этот. Не закончила
/// вовремя — больше ничего не получит: очередь зависших кадров и вешает экран.
fn one_at_a_time(device: Res<RenderDevice>, info: Res<RenderAdapterInfo>, pulse: Res<Pulse>, mut frames: Local<u32>) {
    let from = Instant::now();
    let limit = if software(&info) { 60.0 } else { GPU_WAIT };
    let done = device.poll(PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs_f32(limit)) }).is_ok();
    let took = from.elapsed().as_micros() as u64;
    *frames += 1;
    pulse.0.gpu.store(took, Relaxed);
    // первые кадры ещё собирают шейдеры
    if *frames > 10 {
        pulse.0.worst.fetch_max(took, Relaxed);
    }
    if !done {
        let mut log = Log::more();
        log.line(&format!("видеокарта не закончила кадр {} за {limit} с, новых кадров не даю", *frames));
        // даём ей время опомниться самой и только потом уходим
        let _ = device.poll(PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) });
        log.line("закрываю игру");
        std::process::abort();
    }
}

/// На карте остаётся только кусок: ходить дальше некуда, места с клавишами — внутри.
fn only_piece(mut defs: ResMut<Assets<WalkDef>>, mut done: Local<bool>) {
    if *done || defs.is_empty() {
        return;
    }
    *done = true;
    for (_, d) in defs.iter_mut() {
        let inside = |p: Vec3| PIECE.holds(dusk_walk::solid::chunk_at(p));
        d.squares.retain(|s| PIECE.holds(*s));
        d.starts.retain(|s| inside(s.2));
        d.hidden.clear();
        d.edges.clear();
    }
}

fn hide_chunks(mut new: Query<&mut Visibility, Added<Chunk>>) {
    for mut v in &mut new {
        *v = Visibility::Hidden;
    }
}

/// Квадраты появляются по одному, от ближнего, и только пока видеокарте легко.
fn show_chunks(
    ready: Res<WorldReady>,
    pulse: Res<Pulse>,
    info: Option<Res<RenderAdapterInfo>>,
    time: Res<Time<Real>>,
    mut chunks: Query<(&Chunk, &mut Visibility)>,
    mut next: Local<f32>,
) {
    let t = time.elapsed_secs();
    if !ready.0 || t < *next {
        return;
    }
    *next = t + 0.5;
    let soft = info.is_some_and(|i| software(&i));
    if pulse.0.gpu.load(Relaxed) > 50_000 && !soft {
        return;
    }
    let far = |c: &Chunk| Vec2::new((c.0 as f32 + 0.5) * 64.0, -(c.1 as f32 + 0.5) * 64.0).distance(PIECE.at.xz());
    let near = chunks.iter_mut().filter(|(_, v)| **v == Visibility::Hidden).min_by(|a, b| far(a.0).total_cmp(&far(b.0)));
    if let Some((_, mut v)) = near {
        *v = Visibility::Inherited;
        pulse.0.shown.fetch_add(1, Relaxed);
    }
}

fn no_sun_shadows(mut suns: Query<&mut DirectionalLight, Added<DirectionalLight>>) {
    for mut s in &mut suns {
        s.shadow_maps_enabled = false;
    }
}

/// Минута прошла — закрыться по-хорошему.
fn enough(ready: Res<WalkReady>, time: Res<Time<Real>>, mut from: Local<Option<f32>>, mut exit: MessageWriter<AppExit>, mut said: Local<bool>) {
    if !ready.0 || *said {
        return;
    }
    let t = time.elapsed_secs();
    if t - *from.get_or_insert(t) > SMALL_TIME {
        *said = true;
        Log::more().line("минута прошла, закрываюсь сама: всё хорошо");
        println!("\nМинута прошла без зависаний, игра закрылась сама. Журнал: {LOG}");
        exit.write(AppExit::Success);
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
        assert_eq!(verdict(false, true, 15.0, None), None);
        assert!(verdict(false, true, 21.0, None).is_some());
        // идёт
        assert_eq!(verdict(true, true, 1.0, Some(200)), None);
        assert!(verdict(true, true, 9.0, Some(0)).is_some());
        assert!(verdict(true, true, 1.5, Some(4)).is_some());
        // свёрнута: не трогать
        assert_eq!(verdict(true, false, 600.0, Some(0)), None);
    }
}
