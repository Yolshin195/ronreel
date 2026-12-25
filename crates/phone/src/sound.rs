//! Звук ролика: микрофон, динамики и сведение дорожек.
//!
//! Микрофон открывается только на время записи и сразу закрывается. Всё
//! остаётся на компьютере: дорожки лежат во временной папке, пока ролик
//! собирается, и потом удаляются.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Частота дорожек ролика.
pub const RATE: u32 = 48_000;

/// Кусок речи: один канал, `RATE`.
#[derive(Debug, Default, Clone)]
pub struct Clip {
    pub samples: Vec<f32>,
}

impl Clip {
    pub fn from_wav(path: &Path) -> Result<Self, String> {
        let mut r = hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let spec = r.spec();
        let all: Result<Vec<f32>, _> = match spec.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().collect(),
            hound::SampleFormat::Int => {
                let k = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
                r.samples::<i32>().map(|s| s.map(|s| s as f32 * k)).collect()
            }
        };
        let all = all.map_err(|e| format!("{}: {e}", path.display()))?;
        let ch = spec.channels.max(1) as usize;
        let mono: Vec<f32> = all.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
        Ok(Self { samples: resample(&mono, spec.sample_rate, RATE) })
    }

    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / RATE as f32
    }

    /// Громкость (0..1) вокруг секунды `t` — для рта и подпрыгивания.
    pub fn level_at(&self, t: f32) -> f32 {
        let mid = (t.max(0.0) * RATE as f32) as usize;
        let from = mid.saturating_sub(RATE as usize / 50).min(self.samples.len());
        let to = (mid + RATE as usize / 50).min(self.samples.len());
        loudness(rms(&self.samples[from..to]))
    }
}

/// Громкость в шкале 0..1, как её слышно: −45 дБ — ноль, −12 дБ — единица.
pub fn loudness(rms: f32) -> f32 {
    ((20.0 * rms.max(1e-6).log10() + 45.0) / 33.0).clamp(0.0, 1.0)
}

pub fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

pub fn write_wav(path: &Path, samples: &[f32]) -> Result<(), String> {
    let spec =
        hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let e = |e: hound::Error| format!("{}: {e}", path.display());
    let mut w = hound::WavWriter::create(path, spec).map_err(e)?;
    for s in samples {
        w.write_sample(*s).map_err(e)?;
    }
    w.finalize().map_err(e)
}

/// Смена частоты фильтром sinc (без звона и «песка» от простой линейной).
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || x.is_empty() {
        return x.to_vec();
    }
    const HALF: f64 = 16.0;
    let ratio = from as f64 / to as f64;
    let cut = (1.0 / ratio).min(1.0) * 0.96;
    let reach = HALF / cut;
    let n = (x.len() as f64 / ratio).round() as usize;
    (0..n)
        .map(|i| {
            let c = i as f64 * ratio;
            let lo = (c - reach).ceil().max(0.0) as usize;
            let hi = ((c + reach).floor() as usize).min(x.len() - 1);
            let mut sum = 0.0;
            for (k, s) in x.iter().enumerate().take(hi + 1).skip(lo) {
                let d = k as f64 - c;
                let window = 0.5 + 0.5 * (std::f64::consts::PI * d / reach).cos();
                let p = std::f64::consts::PI * d * cut;
                let sinc = if p.abs() < 1e-9 { 1.0 } else { p.sin() / p };
                sum += *s as f64 * sinc * window * cut;
            }
            sum as f32
        })
        .collect()
}

/// Усиление, при котором речь на дорожке звучит на −20 дБ. Тишину между
/// фразами не считаем. Пустая дорожка — `None`.
pub fn speech_gain(track: &[f32]) -> Option<f32> {
    let win = RATE as usize / 20;
    let levels: Vec<f32> = track.chunks(win).map(rms).collect();
    let peak = levels.iter().copied().fold(0.0, f32::max);
    if peak < 5e-4 {
        return None;
    }
    let loud: Vec<f32> = levels.into_iter().filter(|l| *l > peak * 0.1).collect();
    let speech = rms(&loud);
    Some((0.1 / speech).clamp(0.1, 30.0))
}

/// Реплики на своих секундах в одной дорожке.
pub fn place(lines: &[(f64, Arc<Clip>)], seconds: f64) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * RATE as f64) as usize];
    for (at, clip) in lines {
        let at = (at.max(0.0) * RATE as f64) as usize;
        for (o, s) in out.iter_mut().skip(at).zip(&clip.samples) {
            *o += s;
        }
    }
    out
}

/// Без наушников микрофон слышит голос Claude из динамиков, и в ролике
/// выходит эхо. Поэтому, пока говорит Claude, приглушаем микрофон.
pub fn duck(mic: &mut [f32], lines: &[(f64, Arc<Clip>)]) {
    const RAMP: f64 = 0.08;
    // Хвост: звук доходит до микрофона позже и ещё гуляет по комнате.
    const TAIL: f64 = 0.3;
    for (at, clip) in lines {
        let (from, to) = (at - RAMP, at + clip.seconds() as f64 + TAIL);
        let i0 = ((from * RATE as f64).max(0.0) as usize).min(mic.len());
        let i1 = (((to + RAMP) * RATE as f64).max(0.0) as usize).min(mic.len());
        for (k, s) in mic[i0..i1].iter_mut().enumerate() {
            let t = (i0 + k) as f64 / RATE as f64;
            let edge = ((t - from) / RAMP).min((to + RAMP - t) / RAMP).clamp(0.0, 1.0);
            *s *= 1.0 - edge as f32;
        }
    }
}

/// Слышно ли человека. Порог сам подстраивается под шум комнаты.
#[derive(Debug, Clone)]
pub struct VoiceDetector {
    floor: f32,
    hold: f32,
}

impl Default for VoiceDetector {
    fn default() -> Self {
        Self { floor: 0.003, hold: 0.0 }
    }
}

impl VoiceDetector {
    pub fn step(&mut self, level: f32, dt: f32) -> bool {
        // Шум: вниз быстро, вверх медленно, чтобы речь его не подняла.
        let k = if level < self.floor { dt * 6.0 } else { dt * 0.05 };
        self.floor += (level - self.floor) * k.min(1.0);
        self.floor = self.floor.clamp(5e-4, 0.03);
        self.hold = if level > (self.floor * 3.5).max(0.005) { 0.25 } else { (self.hold - dt).max(0.0) };
        self.hold > 0.0
    }
}

// ---------- микрофон ----------

#[derive(Default)]
pub struct Heard {
    samples: Vec<f32>,
    rate: u32,
    /// Когда записан самый первый отсчёт.
    first: Option<Instant>,
    /// Был ли хоть один ненулевой отсчёт (macOS без разрешения даёт нули).
    alive: bool,
    error: Option<String>,
}

/// Откуда берётся голос человека.
pub enum Mic {
    Device { heard: Arc<Mutex<Heard>>, _stop: Sender<()>, name: String },
    /// Файл вместо микрофона — для проверок. Идёт по часам записи.
    File { clip: Clip },
    /// Без микрофона: говорит только Claude.
    Off,
}


fn push<T: SizedSample>(heard: &Mutex<Heard>, data: &[T], channels: usize, delay: Duration)
where
    f32: FromSample<T>,
{
    let now = Instant::now();
    let mut h = heard.lock().unwrap();
    let frames = data.len() / channels;
    // Первый отсчёт записан не позже, чем «сейчас минус всё услышанное».
    // Буферы приходят неровно, поэтому берём самую раннюю оценку из всех.
    let rate = h.rate.max(1) as f64;
    let all = Duration::from_secs_f64((h.samples.len() + frames) as f64 / rate);
    // Задержку самого микрофона сообщает система; явно странную не берём.
    let hardware = delay.saturating_sub(Duration::from_secs_f64(frames as f64 / rate));
    let hardware = if hardware < Duration::from_millis(80) { hardware } else { Duration::ZERO };
    if let Some(t) = now.checked_sub(all + hardware) {
        h.first = Some(h.first.map_or(t, |f| f.min(t)));
    }
    for f in data.chunks_exact(channels) {
        let s = f.iter().map(|s| f32::from_sample_(*s)).sum::<f32>() / channels as f32;
        h.alive |= s != 0.0;
        h.samples.push(s);
    }
}

impl Mic {
    /// `which`: пусто — микрофон по умолчанию, `off`, `file:путь.wav` или
    /// часть имени устройства («MacBook»).
    pub fn open(which: &str) -> Result<Self, String> {
        if which == "off" {
            return Ok(Mic::Off);
        }
        if let Some(p) = which.strip_prefix("file:") {
            return Ok(Mic::File { clip: Clip::from_wav(Path::new(p))? });
        }
        let host = cpal::default_host();
        let title = |d: &cpal::Device| d.description().map(|d| d.name().to_string()).unwrap_or_default();
        let device = if which.is_empty() {
            host.default_input_device().ok_or("микрофон не найден")?
        } else {
            let all: Vec<_> = host.input_devices().map_err(|e| format!("микрофоны: {e}"))?.collect();
            let names: Vec<_> = all.iter().map(title).collect();
            let want = which.to_lowercase();
            let i = names.iter().position(|n| n.to_lowercase().contains(&want));
            let i = i.ok_or_else(|| format!("нет микрофона «{which}». Есть: {}", names.join(", ")))?;
            all.into_iter().nth(i).unwrap()
        };
        let name = title(&device);
        let cfg = device.default_input_config().map_err(|e| format!("микрофон «{name}»: {e}"))?;
        let heard = Arc::new(Mutex::new(Heard { rate: cfg.sample_rate(), ..Default::default() }));
        heard.lock().unwrap().samples.reserve(cfg.sample_rate() as usize * 120);
        let (stop, stopped) = channel::<()>();
        let (ok, opened) = channel();
        let h = heard.clone();
        // Поток звука живёт в своём потоке: на части систем его нельзя
        // передавать между потоками. Закрылся канал — микрофон выключен.
        std::thread::spawn(move || {
            let channels = cfg.channels().max(1) as usize;
            let sc: cpal::StreamConfig = cfg.config();
            macro_rules! open {
                ($t:ty) => {{
                    let (h, e) = (h.clone(), h.clone());
                    device.build_input_stream(
                        sc.clone(),
                        move |data: &[$t], info: &cpal::InputCallbackInfo| {
                            let ts = info.timestamp();
                            push(&h, data, channels, ts.callback.duration_since(ts.capture));
                        },
                        move |err| {
                            if !matches!(err.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
                                e.lock().unwrap().error = Some(err.to_string());
                            }
                        },
                        None,
                    )
                }};
            }
            let stream = match cfg.sample_format() {
                SampleFormat::F32 => open!(f32),
                SampleFormat::I16 => open!(i16),
                SampleFormat::I32 => open!(i32),
                SampleFormat::U8 => open!(u8),
                f => {
                    let _ = ok.send(Err(format!("микрофон в формате {f} не поддержан")));
                    return;
                }
            };
            match stream.and_then(|s| s.play().map(|_| s)) {
                Ok(s) => {
                    let _ = ok.send(Ok(()));
                    let _ = stopped.recv(); // ждём, пока Mic не выбросят
                    drop(s);
                }
                Err(e) => {
                    let _ = ok.send(Err(format!("микрофон не открылся: {e}")));
                }
            }
        });
        opened.recv_timeout(Duration::from_secs(5)).map_err(|_| "микрофон не ответил за 5 секунд".to_string())??;
        Ok(Mic::Device { heard, _stop: stop, name })
    }

    pub fn name(&self) -> String {
        match self {
            Mic::Device { name, .. } => name.clone(),
            Mic::File { .. } => "файл вместо микрофона".into(),
            Mic::Off => "выключен".into(),
        }
    }

    /// Пошёл ли звук (можно начинать отсчёт ролика).
    pub fn ready(&self) -> bool {
        match self {
            Mic::Device { heard, .. } => heard.lock().unwrap().first.is_some(),
            _ => true,
        }
    }

    /// Уровень сейчас; `t` — секунда записи (нужна файлу).
    pub fn level(&self, t: f64) -> f32 {
        match self {
            Mic::Device { heard, .. } => {
                let h = heard.lock().unwrap();
                let n = (h.rate as usize / 16).min(h.samples.len());
                rms(&h.samples[h.samples.len() - n..])
            }
            Mic::File { clip } => {
                let to = ((t.max(0.0) * RATE as f64) as usize).min(clip.samples.len());
                rms(&clip.samples[to.saturating_sub(RATE as usize / 16)..to])
            }
            Mic::Off => 0.0,
        }
    }

    /// Что не так с микрофоном, если что-то не так.
    pub fn trouble(&self, open_for: f32) -> Option<String> {
        let Mic::Device { heard, .. } = self else { return None };
        let h = heard.lock().unwrap();
        if let Some(e) = &h.error {
            return Some(format!("микрофон: {e}"));
        }
        (!h.alive && open_for > 1.5).then(|| {
            "микрофон молчит: разрешите его для Терминала (Системные настройки → Конфиденциальность и безопасность → Микрофон)".into()
        })
    }

    /// Дорожка голоса ровно с момента `start` длиной `seconds`.
    pub fn track(&self, start: Instant, seconds: f64) -> Vec<f32> {
        let len = (seconds * RATE as f64) as usize;
        let mut out = match self {
            Mic::Device { heard, .. } => {
                let h = heard.lock().unwrap();
                let Some(first) = h.first else { return vec![0.0; len] };
                let rate = h.rate as f64;
                if start >= first {
                    let skip = ((start - first).as_secs_f64() * rate).round() as usize;
                    resample(h.samples.get(skip..).unwrap_or(&[]), h.rate, RATE)
                } else {
                    let pad = ((first - start).as_secs_f64() * RATE as f64).round() as usize;
                    let mut v = vec![0.0; pad];
                    v.extend(resample(&h.samples, h.rate, RATE));
                    v
                }
            }
            Mic::File { clip } => clip.samples.clone(),
            Mic::Off => vec![],
        };
        out.resize(len, 0.0);
        out
    }
}

// ---------- динамики ----------

/// Голос Claude в наушники. Поток открывается перед первой репликой.
#[derive(Default)]
pub struct Speaker {
    playing: Arc<Mutex<Vec<(Arc<Clip>, f64)>>>,
    stream: Option<Sender<()>>,
    broken: Arc<Mutex<Option<String>>>,
}

fn fill<T: SizedSample + FromSample<f32>>(out: &mut [T], channels: usize, step: f64, playing: &Mutex<Vec<(Arc<Clip>, f64)>>) {
    let mut p = playing.lock().unwrap();
    for frame in out.chunks_mut(channels) {
        let mut s = 0.0;
        for (clip, pos) in p.iter_mut() {
            let i = *pos as usize;
            let k = (*pos - i as f64) as f32;
            let a = clip.samples.get(i).copied().unwrap_or(0.0);
            let b = clip.samples.get(i + 1).copied().unwrap_or(0.0);
            s += a + (b - a) * k;
            *pos += step;
        }
        frame.fill(T::from_sample_(s.clamp(-1.0, 1.0)));
    }
    p.retain(|(c, pos)| (*pos as usize) < c.samples.len());
}

impl Speaker {
    pub fn open(&mut self) -> Result<(), String> {
        if self.broken.lock().unwrap().take().is_some() {
            self.stream = None; // устройство сменилось (надели наушники) — открыть заново
        }
        if self.stream.is_some() {
            return Ok(());
        }
        let (stop, stopped) = channel::<()>();
        let (ok, opened) = channel();
        let (playing, broken) = (self.playing.clone(), self.broken.clone());
        std::thread::spawn(move || {
            let run = || -> Result<cpal::Stream, String> {
                let device = cpal::default_host().default_output_device().ok_or("динамики не найдены")?;
                let cfg = device.default_output_config().map_err(|e| format!("динамики: {e}"))?;
                let channels = cfg.channels().max(1) as usize;
                let step = RATE as f64 / cfg.sample_rate() as f64;
                let sc: cpal::StreamConfig = cfg.config();
                macro_rules! open {
                    ($t:ty) => {{
                        let (p, b) = (playing.clone(), broken.clone());
                        device.build_output_stream(
                            sc.clone(),
                            move |out: &mut [$t], _: &cpal::OutputCallbackInfo| fill(out, channels, step, &p),
                            move |e| {
                                if !matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
                                    *b.lock().unwrap() = Some(e.to_string());
                                }
                            },
                            None,
                        )
                    }};
                }
                let s = match cfg.sample_format() {
                    SampleFormat::F32 => open!(f32),
                    SampleFormat::I16 => open!(i16),
                    SampleFormat::I32 => open!(i32),
                    f => return Err(format!("динамики в формате {f} не поддержаны")),
                };
                s.and_then(|s| s.play().map(|_| s)).map_err(|e| format!("динамики: {e}"))
            };
            match run() {
                Ok(s) => {
                    let _ = ok.send(Ok(()));
                    let _ = stopped.recv();
                    drop(s);
                }
                Err(e) => {
                    let _ = ok.send(Err(e));
                }
            }
        });
        opened.recv_timeout(Duration::from_secs(5)).map_err(|_| "динамики не ответили".to_string())??;
        self.stream = Some(stop);
        Ok(())
    }

    pub fn play(&mut self, clip: Arc<Clip>) -> Result<(), String> {
        self.open()?;
        self.playing.lock().unwrap().push((clip, 0.0));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f32, amp: f32, seconds: f32, rate: u32) -> Vec<f32> {
        (0..(seconds * rate as f32) as usize)
            .map(|i| amp * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    #[test]
    fn resampling_keeps_length_and_loudness() {
        let x = tone(440.0, 0.5, 1.0, 22_050);
        let y = resample(&x, 22_050, RATE);
        assert!((y.len() as i32 - RATE as i32).abs() <= 2);
        assert!((rms(&y[4800..43_200]) - rms(&x)).abs() < 0.01);
    }

    #[test]
    fn quiet_and_loud_speech_end_up_equal() {
        // Речь с паузой: пауза не должна поднимать усиление.
        let mut quiet = tone(200.0, 0.02, 1.0, RATE);
        quiet.extend(vec![0.0; RATE as usize]);
        let loud = tone(200.0, 0.6, 1.0, RATE);
        let a = 0.02 * speech_gain(&quiet).unwrap();
        let b = 0.6 * speech_gain(&loud).unwrap();
        assert!((a / b - 1.0).abs() < 0.05, "{a} {b}");
        assert!(speech_gain(&vec![0.0; 48_000]).is_none());
    }

    #[test]
    fn line_lands_on_its_second() {
        let clip = Arc::new(Clip { samples: vec![0.5; 480] });
        let t = place(&[(1.5, clip)], 2.0);
        assert_eq!(t.len(), 96_000);
        assert_eq!(t[72_000 - 1], 0.0);
        assert_eq!(t[72_000], 0.5);
        assert_eq!(t[72_480], 0.0);
    }

    #[test]
    fn ducking_silences_the_mic_only_under_the_line() {
        let clip = Arc::new(Clip { samples: vec![0.5; RATE as usize] });
        let mut mic = vec![0.3; RATE as usize * 4];
        duck(&mut mic, &[(1.0, clip)]);
        assert_eq!(mic[RATE as usize / 2], 0.3);
        assert_eq!(mic[RATE as usize * 3 / 2], 0.0);
        assert_eq!(mic[RATE as usize * 3], 0.3);
    }

    #[test]
    fn detector_hears_speech_over_room_noise() {
        let mut d = VoiceDetector::default();
        for _ in 0..100 {
            assert!(!d.step(0.002, 0.033));
        }
        assert!(d.step(0.05, 0.033));
        let mut on = 0;
        for _ in 0..30 {
            on += d.step(0.002, 0.033) as i32;
        }
        assert!((5..10).contains(&on), "голос держится около 0,25 с: {on}");
    }

    #[test]
    fn microphone_track_starts_with_the_recording() {
        // Микрофон открылся за 2 с до начала: щелчок на 2,5 с — это 0,5 с ролика.
        let first = Instant::now();
        let mut samples = vec![0.0; 44_100 * 4];
        samples[(44_100.0 * 2.5) as usize] = 1.0;
        let heard = Heard { samples, rate: 44_100, first: Some(first), alive: true, error: None };
        let (stop, _r) = channel();
        let mic = Mic::Device { heard: Arc::new(Mutex::new(heard)), _stop: stop, name: "тест".into() };
        let t = mic.track(first + Duration::from_secs(2), 1.0);
        let peak = t.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert_eq!(t.len(), RATE as usize);
        assert!((peak as i32 - 24_000).abs() < 48, "щелчок на {peak}");
    }
}
