//! Что панель запускает отдельно от живого окна: другую карту (игра
//! перезапускается на ней) и запись ролика (отдельный процесс того же
//! проигрывателя с `SCENE_VIDEO`). Движок про это ничего не знает.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// Карты (сцены) в `assets/scenes`, по имени.
pub fn scenes(assets: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(assets.join("scenes")) else { return vec![] };
    let mut v: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            (p.extension()?.to_str()? == "ron").then(|| p.file_stem()?.to_str().map(String::from))?
        })
        .collect();
    v.sort();
    v
}

/// Параметры перезапуска на другой карте.
pub struct Relaunch<'a> {
    pub scene: &'a str,
    pub vertical: bool,
    /// Файл, который открыть в панели.
    pub edit: Option<PathBuf>,
    /// Что ещё передать как было (`--port 8765`, `--no-mcp`).
    pub keep: &'a [String],
}

/// Перезапустить игру на другой карте. На Linux и macOS процесс заменяется
/// новым (тот же терминал, порт MCP освобождается), в Windows — новый
/// процесс и выход. Возвращает только при ошибке.
pub fn relaunch(r: Relaunch) -> String {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return format!("не найти программу игры: {e}"),
    };
    let mut cmd = Command::new(exe);
    cmd.arg("--play").arg(r.scene);
    if r.vertical {
        cmd.arg("--vertical");
    }
    cmd.args(r.keep);
    if let Some(p) = &r.edit {
        cmd.arg("--edit").arg(p);
    }
    // Автонажатие «Играть» (для проверок) срабатывает и на новой карте.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = cmd.exec();
        format!("не перезапустить игру: {err}")
    }
    #[cfg(not(unix))]
    {
        match cmd.spawn() {
            Ok(_) => std::process::exit(0),
            Err(e) => format!("не перезапустить игру: {e}"),
        }
    }
}

/// Запись ролика в отдельном процессе.
pub struct Recording {
    child: Child,
    pub video: PathBuf,
    log: PathBuf,
    started: Instant,
}

impl Recording {
    /// Записать сценарий `scenario` в `out/<имя>.mp4` рядом с assets.
    pub fn start(assets: &Path, scenario: &Path, name: &str) -> Result<Self, String> {
        let root = assets.canonicalize().unwrap_or_else(|_| assets.to_path_buf());
        let out = root.parent().map(|p| p.join("out")).unwrap_or_else(|| PathBuf::from("out"));
        std::fs::create_dir_all(&out).map_err(|e| format!("не создать {}: {e}", out.display()))?;
        let video = out.join(format!("{name}.mp4"));
        let log = out.join(format!("{name}.log"));
        let log_file = std::fs::File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
        let exe = std::env::current_exe().map_err(|e| format!("не найти программу игры: {e}"))?;
        let child = Command::new(exe)
            .arg(scenario)
            .env("SCENE_VIDEO", &video)
            .env("SCENE_ASSETS", &root)
            .env_remove("SCENE_EDITOR_PLAY")
            .env_remove("SCENE_SHOTS")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log_file)
            .spawn()
            .map_err(|e| format!("не запустить запись: {e}"))?;
        Ok(Self { child, video, log, started: Instant::now() })
    }

    pub fn seconds(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    /// `None` — ещё пишет; `Some(Ok)` — готово; `Some(Err)` — ошибка с концом лога.
    pub fn poll(&mut self) -> Option<Result<(), String>> {
        let status = match self.child.try_wait() {
            Ok(Some(s)) => s,
            Ok(None) => return None,
            Err(e) => return Some(Err(e.to_string())),
        };
        if status.success() && self.video.exists() {
            return Some(Ok(()));
        }
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        let tail: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("ERROR") || l.contains("ошибка") || l.contains("error"))
            .collect();
        let tail = tail.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join("\n");
        Some(Err(if tail.is_empty() {
            format!("запись не удалась ({status}); подробности — {}", self.log.display())
        } else {
            tail
        }))
    }

    /// Показать готовый файл в Finder (только macOS).
    pub fn reveal(&self) {
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("open").arg("-R").arg(&self.video).spawn();
        }
    }
}
