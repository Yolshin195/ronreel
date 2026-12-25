//! Плёнка: кадры камеры уходят в ffmpeg, а после «стоп» к ним
//! добавляются две дорожки звука и получается готовый MP4.
//!
//! Кадр хранится на своём месте по часам записи. Если компьютер не успел
//! нарисовать кадр, на его место встаёт предыдущий, поэтому картинка может
//! дёрнуться, но от звука не отстаёт никогда.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::sound::{self, Clip, Mic};

pub const FPS: u32 = 30;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Stats {
    pub written: u32,
    /// Сколько из них — повтор предыдущего.
    pub repeated: u32,
}

/// Кадры → поток записи → ffmpeg.
pub struct Film {
    tx: Option<SyncSender<(u32, Vec<u8>)>>,
    writer: Option<std::thread::JoinHandle<Result<Stats, String>>>,
    end: Arc<Mutex<Option<u32>>>,
    pub tmp: PathBuf,
}

/// Пишет кадры на свои места, пропуски закрывает предыдущим кадром.
struct Slots<W: Write> {
    out: W,
    last: Vec<u8>,
    stats: Stats,
}

impl<W: Write> Slots<W> {
    fn put(&mut self, index: u32, frame: Vec<u8>) -> std::io::Result<()> {
        if index < self.stats.written {
            return Ok(()); // опоздал: место уже занято повтором
        }
        if self.last.is_empty() {
            self.last = frame.clone();
        }
        self.fill(index)?;
        self.out.write_all(&frame)?;
        self.stats.written += 1;
        self.last = frame;
        Ok(())
    }

    fn fill(&mut self, until: u32) -> std::io::Result<()> {
        while self.stats.written < until && !self.last.is_empty() {
            self.out.write_all(&self.last)?;
            self.stats.written += 1;
            self.stats.repeated += 1;
        }
        Ok(())
    }
}

pub fn ffmpeg_installed() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn encoder(tmp: &Path, w: u32, h: u32) -> Result<Child, String> {
    Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .args(["-s", &format!("{w}x{h}"), "-r", &FPS.to_string(), "-i", "-"])
        // Требования Instagram: H.264, 4:2:0, закрытые GOP, до 25 Мбит/с, без
        // edit list. Последнее — потому и без B-кадров.
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-pix_fmt", "yuv420p"])
        .args(["-bf", "0", "-g", "60", "-maxrate", "20M", "-bufsize", "40M"])
        .args(["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"])
        .arg(tmp)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("не запустить ffmpeg ({e}); поставьте: brew install ffmpeg"))
}

impl Film {
    pub fn start(tmp: PathBuf, w: u32, h: u32) -> Result<Self, String> {
        let mut child = encoder(&tmp, w, h)?;
        // Полсекунды запаса: дальше кадры лучше терять, чем копить память.
        let (tx, rx) = sync_channel::<(u32, Vec<u8>)>(FPS as usize / 2);
        let end = Arc::new(Mutex::new(None));
        let last = end.clone();
        let writer = std::thread::spawn(move || {
            let out = child.stdin.take().ok_or("ffmpeg без входа")?;
            let mut slots = Slots { out, last: vec![], stats: Stats::default() };
            for (i, frame) in rx {
                slots.put(i, frame).map_err(|e| format!("ffmpeg не принимает кадры: {e}"))?;
            }
            if let Some(n) = *last.lock().unwrap() {
                slots.fill(n).map_err(|e| e.to_string())?;
            }
            let stats = slots.stats;
            drop(slots);
            match child.wait() {
                Ok(s) if s.success() => Ok(stats),
                other => Err(format!("ffmpeg завершился с ошибкой: {other:?}")),
            }
        });
        Ok(Self { tx: Some(tx), writer: Some(writer), end, tmp })
    }

    pub fn sender(&self) -> Option<SyncSender<(u32, Vec<u8>)>> {
        self.tx.clone()
    }

    /// Дописать до `frames` кадров и закрыть файл.
    fn finish(mut self, frames: u32) -> Result<Stats, String> {
        *self.end.lock().unwrap() = Some(frames);
        self.tx = None;
        self.writer.take().unwrap().join().map_err(|_| "запись кадров упала".to_string())?
    }
}

/// Отдать кадр, не задерживая игру.
pub fn send(tx: &SyncSender<(u32, Vec<u8>)>, index: u32, rgba: Vec<u8>) {
    if let Err(TrySendError::Disconnected(_)) = tx.try_send((index, rgba)) {
        bevy::log::warn!("кадр {index}: запись уже закрыта");
    }
}

/// Всё, что нужно, чтобы собрать ролик после «стоп».
pub struct Take {
    pub film: Film,
    pub mic: Mic,
    pub start: Instant,
    pub seconds: f64,
    /// Реплики Claude: секунда ролика и звук.
    pub lines: Vec<(f64, Arc<Clip>)>,
    /// Звук идёт из динамиков, а не в наушники.
    pub speakers: bool,
    pub out: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Done {
    pub path: PathBuf,
    pub seconds: f64,
    pub stats: Stats,
    /// Человека в ролике не слышно.
    pub mic_silent: bool,
}

/// Собрать готовый MP4. Идёт в своём потоке: сцена при этом живёт.
pub fn develop(t: Take) -> Result<Done, String> {
    // Сначала выключаем микрофон, потом занимаемся файлами.
    let mut mic = t.mic.track(t.start, t.seconds);
    drop(t.mic);
    if t.speakers {
        sound::duck(&mut mic, &t.lines);
    }
    let claude = sound::place(&t.lines, t.seconds);
    let tmp = t.film.tmp.clone();
    let stats = t.film.finish((t.seconds * FPS as f64).round() as u32)?;
    if stats.written == 0 {
        std::fs::remove_file(&tmp).ok();
        return Err("ни одного кадра не записано".into());
    }

    let (mic_wav, claude_wav) = (tmp.with_extension("mic.wav"), tmp.with_extension("claude.wav"));
    let (g_mic, g_claude) = (sound::speech_gain(&mic), sound::speech_gain(&claude));
    sound::write_wav(&mic_wav, &mic)?;
    sound::write_wav(&claude_wav, &claude)?;
    // Оба голоса — к одной громкости, затем весь ролик к −14 LUFS, как в
    // Shorts и Reels. У микрофона срезаем гул ниже 80 Гц и ровный шум;
    // шумодав задерживает звук на 1200 отсчётов (измерено) — возвращаем.
    let voices = format!(
        "[1:a]highpass=f=80,afftdn=nr=8:nf=-45,atrim=start_sample=1200,asetpts=PTS-STARTPTS,volume={:.3}[m];[2:a]volume={:.3}[c];[m][c]amix=inputs=2:normalize=0",
        g_mic.unwrap_or(0.0),
        g_claude.unwrap_or(0.0)
    );
    let master = if g_mic.is_some() || g_claude.is_some() {
        ",loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000"
    } else {
        "" // полная тишина: выравнивать нечего
    };
    // AAC добавляет в начало 1024 пустых отсчёта. Обычно их прячет edit list,
    // но его Instagram не хочет — поэтому сразу сдвигаем звук на столько же.
    let tail = ",atrim=start_sample=1024,asetpts=PTS-STARTPTS[a]";
    let status = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(&tmp)
        .arg("-i")
        .arg(&mic_wav)
        .arg("-i")
        .arg(&claude_wav)
        .args(["-filter_complex", &format!("{voices}{master}{tail}")])
        .args(["-map", "0:v", "-map", "[a]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-ac", "2"])
        .args(["-t", &format!("{:.3}", t.seconds), "-movflags", "+faststart", "-use_editlist", "0"])
        .arg(&t.out)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!("звук не свёлся; картинка и дорожки остались рядом: {}", tmp.display()));
    }
    for f in [&tmp, &mic_wav, &claude_wav] {
        std::fs::remove_file(f).ok();
    }
    Ok(Done { path: t.out, seconds: t.seconds, stats, mic_silent: g_mic.is_none() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_frames_are_filled_so_time_never_slips() {
        let mut out = Vec::new();
        let mut s = Slots { out: &mut out, last: vec![], stats: Stats::default() };
        s.put(0, vec![b'a']).unwrap();
        s.put(1, vec![b'b']).unwrap();
        s.put(4, vec![b'c']).unwrap(); // кадры 2 и 3 не успели
        s.put(3, vec![b'x']).unwrap(); // опоздавший не сдвигает остальных
        s.fill(6).unwrap();
        assert_eq!(s.stats, Stats { written: 6, repeated: 3 });
        assert_eq!(out, b"abbbcc");
    }

    #[test]
    fn late_first_frame_still_starts_at_zero() {
        let mut out = Vec::new();
        let mut s = Slots { out: &mut out, last: vec![], stats: Stats::default() };
        s.put(2, vec![b'a']).unwrap();
        assert_eq!(out, b"aaa");
    }

    /// Настоящий ffmpeg: картинка и звук одной длины, обе дорожки на месте.
    #[test]
    fn finished_clip_has_picture_and_sound() {
        if !ffmpeg_installed() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ronreel-film-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let film = Film::start(dir.join("v.tmp.mp4"), 64, 112).unwrap();
        let tx = film.sender().unwrap();
        for i in 0..30u32 {
            tx.send((i, vec![(i * 8) as u8; 64 * 112 * 4])).unwrap();
        }
        drop(tx);
        let voice = Arc::new(Clip {
            samples: (0..24_000).map(|i| 0.2 * (i as f32 * 0.03).sin()).collect(),
        });
        let out = dir.join("v.mp4");
        let d = develop(Take {
            film,
            mic: Mic::Off,
            start: Instant::now(),
            seconds: 1.0,
            lines: vec![(0.3, voice)],
            speakers: false,
            out: out.clone(),
        })
        .unwrap();
        assert_eq!(d.stats.written, 30);
        assert!(d.mic_silent);
        assert!(out.metadata().unwrap().len() > 1000);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "временные файлы убраны");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
