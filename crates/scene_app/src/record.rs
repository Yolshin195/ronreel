//! Запись ролика без участия человека: GIF, видео MP4 и обложка.
//!
//! - `SCENE_GIF=docs/demo.gif` — GIF для README (`SCENE_GIF_FPS`=12, `SCENE_GIF_WIDTH`=480).
//!   Кадр рисуется вдвое крупнее и уменьшается фильтром Lanczos — текст чёткий.
//! - `SCENE_VIDEO=out/first.mp4` — видео в полном размере кадра (`SCENE_VIDEO_FPS`=30)
//!   и рядом обложка `first_cover.png`; нужен `ffmpeg` в PATH.
//! - `SCENE_COVER=out/cover.png` — только обложка.
//!
//! Время сцены идёт ровными шагами 1/fps, поэтому запись плавная даже на
//! медленной машине. Перед стартом ждём, пока движок нарисует первый кадр.

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured};
use image::RgbaImage;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::player::Player;
use crate::scene::SceneAssets;

/// Пауза на последнем кадре, секунд.
const HOLD_END: f32 = 1.0;

pub enum Output {
    Gif { path: PathBuf, width: u32 },
    Video { path: PathBuf },
    Cover { path: PathBuf },
}

/// Видео: кадры уходят в stdin ffmpeg строго по порядку.
struct VideoSink {
    child: Option<Child>,
    next: u32,
    pending: BTreeMap<u32, Vec<u8>>,
}

impl VideoSink {
    fn push(&mut self, index: u32, rgba: Vec<u8>) {
        self.pending.insert(index, rgba);
        while let Some(bytes) = self.pending.remove(&self.next) {
            if let Some(stdin) = self.child.as_mut().and_then(|c| c.stdin.as_mut()) {
                if let Err(e) = stdin.write_all(&bytes) {
                    error!("ffmpeg не принимает кадры: {e}");
                }
            }
            self.next += 1;
        }
    }
}

#[derive(PartialEq)]
enum CoverPhase {
    Pending,
    /// Надпись показана, ждём кадр, чтобы она отрисовалась.
    Showing(u32),
    Saving,
    Done,
}

#[derive(Component)]
pub struct CoverOverlay;

#[derive(Resource)]
pub struct Recorder {
    pub output: Output,
    pub fps: u32,
    ready: bool,
    warm_frames: u32,
    probe: Arc<Mutex<Option<bool>>>,
    probe_pending: bool,
    requested: u32,
    finished_requesting: bool,
    gif_frames: Arc<Mutex<Vec<(u32, RgbaImage)>>>,
    video: Option<Arc<Mutex<VideoSink>>>,
    video_tmp: PathBuf,
    cover: CoverPhase,
    cover_at: f32,
    cover_title: Option<String>,
    cover_path: Option<PathBuf>,
    cover_saved: Arc<AtomicBool>,
}

fn env_u32(k: &str, d: u32) -> u32 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// `out/first.mp4` -> `out/first_cover.png`.
pub fn cover_path_for(video: &Path) -> PathBuf {
    let stem = video.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    video.with_file_name(format!("{stem}_cover.png"))
}

impl Recorder {
    pub fn from_env(scenario: &scene_core::Scenario) -> Option<Self> {
        let output = if let Ok(p) = std::env::var("SCENE_VIDEO") {
            Output::Video { path: p.into() }
        } else if let Ok(p) = std::env::var("SCENE_GIF") {
            Output::Gif { path: p.into(), width: env_u32("SCENE_GIF_WIDTH", 480).clamp(64, 1920) }
        } else if let Ok(p) = std::env::var("SCENE_COVER") {
            Output::Cover { path: p.into() }
        } else {
            return None;
        };
        let (fps, cover_path) = match &output {
            Output::Gif { .. } => (env_u32("SCENE_GIF_FPS", 12), None),
            Output::Video { path } => (env_u32("SCENE_VIDEO_FPS", 30), Some(cover_path_for(path))),
            Output::Cover { path } => (30, Some(path.clone())),
        };
        let video_tmp = match &output {
            Output::Video { path } => path.with_extension("tmp.mp4"),
            _ => PathBuf::new(),
        };
        Some(Self {
            output,
            fps: fps.clamp(1, 60),
            ready: false,
            warm_frames: 0,
            probe: Arc::default(),
            probe_pending: false,
            requested: 0,
            finished_requesting: false,
            gif_frames: Arc::default(),
            video: None,
            video_tmp,
            cover: if cover_path.is_some() { CoverPhase::Pending } else { CoverPhase::Done },
            cover_at: scenario.cover_time(),
            cover_title: scenario.cover_title().map(str::to_string),
            cover_path,
            cover_saved: Arc::default(),
        })
    }

    /// Ширина окна при записи (None — полный размер кадра).
    pub fn window_width(&self) -> Option<u32> {
        match self.output {
            // Рисуем вдвое крупнее, потом уменьшаем (сглаживание и чёткий текст).
            Output::Gif { width, .. } => Some(width * 2),
            _ => None,
        }
    }

    /// Двигать ли время сцены в этом кадре.
    pub fn advancing(&self) -> bool {
        self.ready && matches!(self.cover, CoverPhase::Pending | CoverPhase::Done)
    }

    pub fn dt(&self) -> f32 {
        1.0 / self.fps as f32
    }

    fn start_video(&mut self, w: u32, h: u32) -> Result<(), String> {
        let Output::Video { path } = &self.output else { return Ok(()) };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let child = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{w}x{h}"), "-r", &self.fps.to_string(), "-i", "-"])
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-movflags", "+faststart"])
            .arg(&self.video_tmp)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("не удалось запустить ffmpeg ({e}); установите ffmpeg"))?;
        self.video = Some(Arc::new(Mutex::new(VideoSink { child: Some(child), next: 0, pending: BTreeMap::new() })));
        Ok(())
    }
}

/// Похоже ли изображение на отрисованную сцену (не пустой фон).
fn looks_rendered(img: &RgbaImage) -> bool {
    let bg = img.get_pixel(0, 0).0;
    let differs = img
        .pixels()
        .step_by(7)
        .filter(|p| p.0.iter().zip(bg).take(3).any(|(a, b)| a.abs_diff(b) > 30))
        .count();
    differs * 7 * 20 > (img.width() * img.height()) as usize // больше 5%
}

pub fn record(
    mut commands: Commands,
    player: Res<Player>,
    rec: Option<ResMut<Recorder>>,
    assets: Res<SceneAssets>,
    windows: Query<&Window>,
    overlays: Query<Entity, With<CoverOverlay>>,
    mut exit: MessageWriter<AppExit>,
    library: Res<crate::models::ModelLibrary>,
    server: Res<AssetServer>,
    fitting: Query<(), With<crate::models::FitTo>>,
    skins: Query<(), With<crate::humanoid::PendingSkin>>,
    world: Option<Res<dusk_world::WorldReady>>,
) {
    let Some(mut rec) = rec else { return };

    // 1. Ждём, пока движок нарисует сцену (на медленной машине — секунды).
    if !rec.ready {
        rec.warm_frames += 1;
        let probe = rec.probe.lock().unwrap().take();
        if let Some(ok) = probe {
            rec.probe_pending = false;
            // Модели из библиотеки загружены и подогнаны по размеру.
            let models_ready = library.loaded(&server) && fitting.is_empty() && skins.is_empty()
                && world.as_ref().is_none_or(|w| w.0);
            if ok && models_ready && rec.warm_frames > 10 {
                rec.ready = true;
                if let Ok(win) = windows.single() {
                    let (w, h) = (win.physical_width(), win.physical_height());
                    if let Err(e) = rec.start_video(w, h) {
                        error!("{e}");
                        exit.write(AppExit::error());
                    }
                }
                info!("запись началась");
            }
        }
        if !rec.ready && !rec.probe_pending {
            rec.probe_pending = true;
            let probe = rec.probe.clone();
            commands.spawn(Screenshot::primary_window()).observe(move |c: On<ScreenshotCaptured>| {
                let ok = c.image.clone().try_into_dynamic().map(|i| looks_rendered(&i.to_rgba8()));
                *probe.lock().unwrap() = Some(ok.unwrap_or(false));
            });
        }
        return;
    }

    // 2. Обложка: время стоит, показываем надпись, сохраняем кадр.
    match rec.cover {
        CoverPhase::Pending if player.time >= rec.cover_at => {
            if let Some(title) = rec.cover_title.clone() {
                spawn_overlay(&mut commands, &assets, &title);
            }
            rec.cover = CoverPhase::Showing(0);
            return;
        }
        CoverPhase::Showing(n) if n < 2 => {
            rec.cover = CoverPhase::Showing(n + 1);
            return;
        }
        CoverPhase::Showing(_) => {
            let path = rec.cover_path.clone().expect("путь обложки");
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).ok();
            }
            let saved = rec.cover_saved.clone();
            let mut save = save_to_disk(path.clone());
            commands.spawn(Screenshot::primary_window()).observe(move |c: On<ScreenshotCaptured>| {
                save(c);
                saved.store(true, Ordering::SeqCst);
            });
            info!("обложка: {}", path.display());
            rec.cover = CoverPhase::Saving;
            return;
        }
        CoverPhase::Saving => {
            if rec.cover_saved.load(Ordering::SeqCst) {
                for e in &overlays {
                    commands.entity(e).despawn();
                }
                rec.cover = CoverPhase::Done;
                if matches!(rec.output, Output::Cover { .. }) {
                    exit.write(AppExit::Success);
                }
            }
            return;
        }
        _ => {}
    }
    if matches!(rec.output, Output::Cover { .. }) {
        return;
    }

    // 3. Кадр ролика.
    if !rec.finished_requesting {
        if player.time > player.length + HOLD_END {
            rec.finished_requesting = true;
        } else {
            let index = rec.requested;
            rec.requested += 1;
            let gif = rec.gif_frames.clone();
            let gif_width = match rec.output {
                Output::Gif { width, .. } => width,
                _ => 0,
            };
            let video = rec.video.clone();
            commands.spawn(Screenshot::primary_window()).observe(move |c: On<ScreenshotCaptured>| {
                let Ok(img) = c.image.clone().try_into_dynamic() else { return };
                let rgba = img.to_rgba8();
                match &video {
                    Some(v) => v.lock().unwrap().push(index, rgba.into_raw()),
                    None => {
                        let h = (rgba.height() as f32 * gif_width as f32 / rgba.width() as f32).round() as u32;
                        let small = image::imageops::resize(&rgba, gif_width, h, image::imageops::FilterType::Lanczos3);
                        gif.lock().unwrap().push((index, small));
                    }
                }
            });
        }
        return;
    }

    // 4. Все кадры пришли — собираем файл.
    let done = match &rec.video {
        Some(v) => v.lock().unwrap().next,
        None => rec.gif_frames.lock().unwrap().len() as u32,
    };
    if done < rec.requested || rec.cover != CoverPhase::Done {
        return;
    }
    let out = match &rec.output {
        Output::Gif { path, .. } => Ok(path.clone()),
        Output::Video { path } => Err(Some(path.clone())),
        Output::Cover { .. } => Err(None),
    };
    match out {
        Ok(path) => {
            let mut frames = std::mem::take(&mut *rec.gif_frames.lock().unwrap());
            frames.sort_by_key(|(i, _)| *i);
            match crate::gif::write_gif(&path, rec.fps, frames.into_iter().map(|(_, f)| f)) {
                Ok(n) => info!("GIF: {} ({n} кадров, {} fps)", path.display(), rec.fps),
                Err(e) => error!("GIF не записан: {e}"),
            }
        }
        Err(Some(path)) => finish_video(&mut rec, path),
        Err(None) => {}
    }
    exit.write(AppExit::Success);
}

/// Закрывает ffmpeg и вшивает обложку в MP4 как cover art (attached_pic).
fn finish_video(rec: &mut Recorder, path: PathBuf) {
    let Some(sink) = rec.video.take() else { return };
    // Снимки-наблюдатели ещё держат ссылку на sink, поэтому забираем процесс.
    let Some(mut child) = sink.lock().unwrap().child.take() else { return };
    drop(child.stdin.take());
    match child.wait() {
        Ok(s) if s.success() => {}
        other => {
            error!("ffmpeg завершился с ошибкой: {other:?}");
            return;
        }
    }
    let cover = rec.cover_path.clone().unwrap_or_default();
    let muxed = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(&rec.video_tmp)
        .arg("-i")
        .arg(&cover)
        .args(["-map", "0", "-map", "1", "-c", "copy", "-c:v:1", "png", "-disposition:v:1", "attached_pic"])
        .arg(&path)
        .status();
    match muxed {
        Ok(s) if s.success() => {
            std::fs::remove_file(&rec.video_tmp).ok();
            info!("видео: {} (обложка {})", path.display(), cover.display());
        }
        _ => {
            warn!("не удалось вшить обложку, видео без неё");
            std::fs::rename(&rec.video_tmp, &path).ok();
        }
    }
}

/// Крупная надпись на обложке (сверху кадра, по центру).
fn spawn_overlay(commands: &mut Commands, assets: &SceneAssets, title: &str) {
    commands
        .spawn((
            CoverOverlay,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(6.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(title),
                TextFont::from(assets.font.clone()).with_font_size(58.0),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
                BackgroundColor(Color::srgba(0.05, 0.05, 0.1, 0.75)),
                Node {
                    max_width: Val::Percent(88.0),
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(16.0)),
                    border_radius: BorderRadius::all(Val::Px(22.0)),
                    ..default()
                },
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_sits_next_to_video() {
        assert_eq!(cover_path_for(Path::new("out/first.mp4")), Path::new("out/first_cover.png"));
    }

    #[test]
    fn blank_frame_is_not_rendered() {
        let blank = RgbaImage::from_pixel(40, 40, image::Rgba([10, 10, 20, 255]));
        assert!(!looks_rendered(&blank));
        let mut scene = blank.clone();
        for y in 20..40 {
            for x in 0..40 {
                scene.put_pixel(x, y, image::Rgba([120, 120, 140, 255]));
            }
        }
        assert!(looks_rendered(&scene));
    }
}
