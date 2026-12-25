//! Готовые реплики Claude: чтобы снять ролик вдвоём, пока настоящий Claude
//! не подключён по MCP. Обычный текстовый файл:
//!
//! ```text
//! # заметка
//! > что сказать человеку: видно только ему
//! Реплика Claude. | Как её прочитать голосу, если написание другое.
//! ```
//!
//! Каждая реплика ждёт, пока человек скажет своё и замолчит.

use bevy::prelude::Resource;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::{voice, Cue, Line};

/// Кто говорит готовые реплики.
pub const ACTOR: &str = "claude";

/// Реплики, уже озвученные в фоне.
#[derive(Resource, Clone, Default)]
pub struct Lines(Arc<Mutex<Vec<Cue>>>);

impl Lines {
    pub fn load(path: Option<&Path>) -> Self {
        let lines = Self::default();
        let Some(path) = path else { return lines };
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("реплики {}: {e}", path.display());
                return lines;
            }
        };
        let cues = parse(&text);
        *lines.0.lock().unwrap() = cues.iter().map(|c| c.0.clone()).collect();
        let out = lines.0.clone();
        std::thread::spawn(move || {
            for (i, (_, read)) in cues.iter().enumerate().filter(|c| !c.1 .1.is_empty()) {
                match voice::for_actor(ACTOR, read) {
                    Ok(clip) => {
                        if let Some(Cue::Say(l)) = out.lock().unwrap().get_mut(i) {
                            l.clip = clip.map(Arc::new);
                        }
                    }
                    Err(e) => return eprintln!("голос: {e}"),
                }
            }
        });
        lines
    }

    pub fn cue(&self) -> Vec<Cue> {
        self.0.lock().unwrap().clone()
    }
}

/// Реплики и то, что читать голосом (у подсказок — пусто).
fn parse(text: &str) -> Vec<(Cue, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.strip_prefix('>') {
            Some(h) => (Cue::Hint(h.trim().into()), String::new()),
            None => {
                let (text, read) = l.split_once('|').unwrap_or((l, l));
                let line = Line { actor: ACTOR.into(), text: text.trim().into(), clip: None, after_pause: true, seconds: None };
                (Cue::Say(line), read.trim().into())
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_and_lines_are_told_apart() {
        let c = parse("# файл\n> Поздоровайся\n\nПривет! Я Claude. | Привет! Я Клод.\nПока");
        assert_eq!(c.len(), 3);
        assert!(matches!(&c[0].0, Cue::Hint(h) if h == "Поздоровайся"));
        assert!(matches!(&c[1].0, Cue::Say(l) if l.text == "Привет! Я Claude." && l.after_pause));
        assert_eq!(c[1].1, "Привет! Я Клод.");
        assert_eq!(c[2].1, "Пока");
    }
}
