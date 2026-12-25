//! Голос Claude: текст → WAV внешней программой на этом же компьютере.
//! Программу легко поменять (`--voice`), движок про неё ничего не знает.
//!
//! - `piper` или `piper:irina` — лёгкая нейросеть Piper (63 МБ), ставит
//!   `tools/voice/install.sh`;
//! - `supertonic` или `supertonic:M1` — нейросеть Supertonic 3 (~400 МБ);
//! - `mac` или `mac:Milena` — встроенный голос macOS (только для проб:
//!   лицензия Apple не разрешает публиковать записи системных голосов);
//! - своя команда с `{out}` и, если нужно, `{text}`; без `{text}` текст идёт
//!   в stdin: `--voice "piper -m ru.onnx -f {out}"`;
//! - `off` — без голоса, только реплики над головой.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use super::sound::Clip;

#[derive(Debug, Clone, PartialEq)]
pub enum Engine {
    Off,
    /// Программа и аргументы с `{out}` и `{text}`.
    Command(Vec<String>),
}

/// Куда `tools/voice/install.sh` ставит Piper и голоса.
fn piper_home() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join(".ronreel").join("voice")
}

/// Есть ли программа в PATH.
fn installed(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

/// Разбить команду на слова; кавычки держат слово с пробелами вместе.
fn words(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quote, mut any) = (vec![], String::new(), None, false);
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => (quote, any) = (Some(c), true),
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (_, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Engine {
    /// Без настройки: Piper, если установлен, на Mac — встроенный голос.
    pub fn pick(setting: Option<&str>) -> Result<Self, String> {
        let piper = piper_home();
        let piper_bin = piper.join("bin").join("piper");
        let auto = if piper_bin.is_file() {
            "piper"
        } else if installed("supertonic") {
            "supertonic"
        } else if cfg!(target_os = "macos") {
            "mac"
        } else {
            "off"
        };
        let s = setting.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(auto);
        let (name, voice) = s.split_once(':').unwrap_or((s, ""));
        let or = |d: &str| if voice.is_empty() { d.to_string() } else { voice.to_string() };
        let cmd = |a: &[&str]| Engine::Command(a.iter().map(|s| s.to_string()).collect());
        Ok(match name {
            "off" => Engine::Off,
            "mac" => cmd(&["say", "-v", &or("Milena"), "--data-format=LEI16@22050", "-o", "{out}", "-f", "-"]),
            // Ищем и рядом с голосами, и в PATH.
            "piper" if !s.contains("{out}") => {
                let bin = if piper_bin.is_file() { piper_bin.to_string_lossy().into_owned() } else { "piper".into() };
                let model = format!("ru_RU-{}-medium", or("dmitri"));
                cmd(&[&bin, "-m", &model, "--data-dir", &piper.to_string_lossy(), "-f", "{out}"])
            }
            "supertonic" => {
                cmd(&["supertonic", "tts", "--lang", "ru", "--voice", &or("M1"), "-o", "{out}", "--", "{text}"])
            }
            _ if s.contains("{out}") => Engine::Command(words(s)),
            _ => return Err(format!("голос «{s}»: нужно piper, supertonic, mac, off или команда с {{out}}")),
        })
    }

    pub fn title(&self) -> &str {
        match self {
            Engine::Off => "off",
            Engine::Command(c) => c.first().map(String::as_str).unwrap_or(""),
        }
    }

    /// Озвучить реплику. Идёт секунду-две, поэтому не в потоке игры.
    pub fn speak(&self, text: &str) -> Result<Option<Clip>, String> {
        let Engine::Command(cmd) = self else { return Ok(None) };
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let out: PathBuf = std::env::temp_dir().join(format!("ronreel-voice-{}-{n}.wav", std::process::id()));
        let result = run(cmd, text, &out).and_then(|_| Clip::from_wav(&out));
        std::fs::remove_file(&out).ok();
        match result {
            Ok(c) if c.seconds() > 0.05 => Ok(Some(trim(c))),
            Ok(_) => Err(format!("{}: получилась тишина", cmd[0])),
            Err(e) => Err(e),
        }
    }
}

/// Убрать тишину по краям: иначе рот и субтитр опережают голос.
fn trim(c: Clip) -> Clip {
    let win = super::sound::RATE as usize / 100;
    let loud = |w: &[f32]| super::sound::rms(w) > 0.004;
    let chunks: Vec<&[f32]> = c.samples.chunks(win).collect();
    let (Some(a), Some(b)) = (chunks.iter().position(|w| loud(w)), chunks.iter().rposition(|w| loud(w))) else {
        return c;
    };
    let (from, to) = (a.saturating_sub(2) * win, ((b + 6) * win).min(c.samples.len()));
    Clip { samples: c.samples[from..to].to_vec() }
}

fn run(cmd: &[String], text: &str, out: &Path) -> Result<(), String> {
    let stdin_text = !cmd.iter().any(|a| a.contains("{text}"));
    let out = out.to_string_lossy();
    let args = cmd[1..].iter().map(|a| a.replace("{out}", &out).replace("{text}", text));
    let mut child = Command::new(&cmd[0])
        .args(args)
        .stdin(if stdin_text { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("не запустить голос «{}»: {e}", cmd[0]))?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(text.as_bytes());
    }
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    if done.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&done.stderr);
    Err(format!("голос «{}»: {}", cmd[0], err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("ошибка")))
}

/// Настройки голоса на всю программу: их читают MCP, Rhai и панель.
pub struct Settings {
    pub engine: Engine,
    /// Кем управляет человек: за него программа не говорит.
    pub human: String,
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();

pub fn configure(s: Settings) {
    let _ = SETTINGS.set(s);
}

/// Озвучить реплику актёра, если у него есть голос.
pub fn for_actor(actor: &str, text: &str) -> Result<Option<Clip>, String> {
    match SETTINGS.get() {
        Some(s) if s.human != actor && actor != "camera" && actor != "scene" => s.engine.speak(text),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_are_picked_by_name_or_command() {
        assert_eq!(Engine::pick(Some("off")).unwrap(), Engine::Off);
        let Engine::Command(c) = Engine::pick(Some("mac:Yuri")).unwrap() else { panic!() };
        assert_eq!(&c[..3], ["say", "-v", "Yuri"]);
        let Engine::Command(c) = Engine::pick(Some("piper:irina")).unwrap() else { panic!() };
        assert_eq!(c[2], "ru_RU-irina-medium");
        let Engine::Command(c) = Engine::pick(Some("piper -m 'my voice.onnx' -f {out}")).unwrap() else { panic!() };
        assert_eq!(c, ["piper", "-m", "my voice.onnx", "-f", "{out}"]);
        assert!(Engine::pick(Some("нечто")).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn any_program_that_writes_wav_can_be_the_voice() {
        // «Голос» — копирование готового файла.
        let wav = std::env::temp_dir().join(format!("ronreel-test-{}.wav", std::process::id()));
        let mut s = vec![0.0; 48_000];
        s.extend(vec![0.4; 24_000]);
        super::super::sound::write_wav(&wav, &s).unwrap();
        let e = Engine::Command(vec!["cp".into(), wav.to_string_lossy().into(), "{out}".into()]);
        let c = e.speak("привет").unwrap().unwrap();
        assert!((c.seconds() - 0.52).abs() < 0.05, "тишина в начале срезана: {}", c.seconds());
        std::fs::remove_file(wav).ok();
        assert!(Engine::Command(vec!["нет-такой-программы".into()]).speak("x").is_err());
    }
}
