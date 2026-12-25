//! Телефон внутри мира: его достают, держат в руке или ставят на штатив,
//! и он снимает вертикальные ролики и фото. Здесь только правила — команды, кадрирование,
//! субтитры, ожидание паузы. Без Bevy, без звука и без файлов.

/// Точка мира: x, y (вверх), z.
pub type V3 = (f32, f32, f32);

/// Команды камеры. Одни и те же с клавиатуры, из MCP и из Rhai.
#[derive(Debug, Clone, PartialEq)]
pub enum CamOp {
    /// Взять телефон в руку (или достать из кармана).
    Take,
    /// Убрать телефон в карман.
    Pocket,
    /// Основная камера, фронтальная (`true`) или другая (`None`).
    Lens {
        front: Option<bool>,
    },
    /// Сделать фото. Можно и во время записи.
    Photo,
    /// Поставить на штатив перед собой.
    Place,
    /// Навести: имя героя, `both` (все в кадре) или «x, y, z».
    Aim { target: String },
    /// Стоит, поворачивается или летит рядом.
    Mode { mode: CamMode },
    /// Крупность плана.
    Size { size: ShotSize },
    /// Склейка: телефон сразу стоит в точке (x, y объектива, z).
    Jump { eye: V3 },
    /// Подсказка человеку в окне игры (в ролик не попадает).
    Hint { text: String },
    /// Включить микрофон, отсчитать `countdown` секунд и писать.
    Start {
        countdown: Option<f32>,
    },
    /// Закончить запись и собрать ролик.
    Stop,
}

/// Как камера ведёт себя сама.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CamMode {
    /// Стоит и смотрит в одну точку.
    Still,
    /// Стоит и поворачивается за тем, кого снимает.
    #[default]
    Track,
    /// Летит перед тем, кого снимает.
    Fly,
}

impl CamMode {
    pub const NAMES: [&'static str; 3] = ["still", "track", "fly"];

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_lowercase().as_str() {
            "still" | "fixed" => CamMode::Still,
            "track" | "turn" => CamMode::Track,
            "fly" | "follow" => CamMode::Fly,
            _ => return None,
        })
    }

    pub fn next(self) -> Self {
        match self {
            CamMode::Still => CamMode::Track,
            CamMode::Track => CamMode::Fly,
            CamMode::Fly => CamMode::Still,
        }
    }

    pub fn russian(self) -> &'static str {
        match self {
            CamMode::Still => "стоит",
            CamMode::Track => "поворачивается сама",
            CamMode::Fly => "летит рядом",
        }
    }
}

/// Крупность плана.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShotSize {
    Close,
    #[default]
    Medium,
    Wide,
}

impl ShotSize {
    pub const NAMES: [&'static str; 3] = ["close", "medium", "wide"];

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_lowercase().as_str() {
            "close" => ShotSize::Close,
            "medium" => ShotSize::Medium,
            "wide" => ShotSize::Wide,
            _ => return None,
        })
    }

    pub fn next(self) -> Self {
        match self {
            ShotSize::Close => ShotSize::Medium,
            ShotSize::Medium => ShotSize::Wide,
            ShotSize::Wide => ShotSize::Close,
        }
    }

    pub fn russian(self) -> &'static str {
        match self {
            ShotSize::Close => "крупно",
            ShotSize::Medium => "средний",
            ShotSize::Wide => "общий",
        }
    }

    /// Половина высоты кадра у героя и насколько центр кадра ниже головы, м.
    fn half_and_drop(self) -> (f32, f32) {
        match self {
            ShotSize::Close => (0.42, 0.06),
            ShotSize::Medium => (0.85, 0.28),
            ShotSize::Wide => (1.6, 0.6),
        }
    }

    /// Расстояние до героя в режиме `Fly`, м.
    pub fn fly_distance(self) -> f32 {
        match self {
            ShotSize::Close => 1.3,
            ShotSize::Medium => 2.0,
            ShotSize::Wide => 3.2,
        }
    }
}

/// Кадр: куда смотреть и вертикальный угол обзора в градусах.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub target: V3,
    pub fov: f32,
}

/// Навести камеру из `eye` на головы `heads`. `aspect` — ширина/высота кадра.
/// Один герой — план по `size`; несколько — кадр не уже, чем нужно, чтобы
/// влезли все, поэтому в вертикальном ролике угол растёт сам.
pub fn frame(eye: V3, heads: &[V3], size: ShotSize, aspect: f32) -> Option<Framing> {
    let first = heads.first()?;
    let (half, drop) = size.half_and_drop();
    // Центр — середина рамки вокруг голов.
    let (mut lo, mut hi) = (*first, *first);
    for h in heads {
        lo = (lo.0.min(h.0), lo.1.min(h.1), lo.2.min(h.2));
        hi = (hi.0.max(h.0), hi.1.max(h.1), hi.2.max(h.2));
    }
    let mid = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0, (lo.2 + hi.2) / 2.0);
    let flat = ((mid.0 - eye.0), (mid.2 - eye.2));
    let dist = (flat.0 * flat.0 + flat.1 * flat.1).sqrt().max(0.3);
    let mut tan = half / dist;
    if heads.len() > 1 {
        // Вправо от взгляда камеры.
        let right = (-flat.1 / dist, flat.0 / dist);
        let ahead = (flat.0 / dist, flat.1 / dist);
        for h in heads {
            let d = (h.0 - eye.0, h.2 - eye.2);
            let depth = (d.0 * ahead.0 + d.1 * ahead.1).max(0.3);
            let side = (d.0 * right.0 + d.1 * right.1).abs() + 0.33;
            tan = tan.max(side / depth / aspect);
        }
    }
    let fov = (2.0 * tan.atan().to_degrees()).clamp(8.0, 85.0);
    // Чем шире кадр, тем ниже центр: над головами не должно быть пусто.
    let shown = (fov / 2.0).to_radians().tan() * dist;
    let drop = if heads.len() > 1 { (shown * 0.17).min(0.4) } else { drop };
    Some(Framing { target: (mid.0, mid.1 - drop, mid.2), fov })
}

/// Где висит камера в режиме `Fly`: чуть сбоку перед лицом героя, который
/// смотрит в сторону `dir` (x, z). `free` говорит, сколько свободно места от
/// головы в эту сторону, чтобы не залететь в стену.
pub fn fly_eye(head: V3, dir: (f32, f32), size: ShotSize, free: impl Fn(V3, f32) -> f32) -> V3 {
    let yaw = dir.0.atan2(dir.1) + 14f32.to_radians();
    let dir = (yaw.sin(), 0.05, yaw.cos());
    let want = size.fly_distance();
    let d = free(dir, want).clamp(0.4, want);
    (head.0 + dir.0 * d, head.1 + dir.1 * d, head.2 + dir.2 * d)
}

/// Кадр на фронталку с вытянутой руки: в центре тот, кто держит, остальные
/// (`others`) входят, если стоят рядом и поместятся в угол обзора.
pub fn selfie(eye: V3, holder: V3, others: &[V3], size: ShotSize, aspect: f32) -> Option<Framing> {
    let dir = |p: V3| (p.0 - eye.0).atan2(p.2 - eye.2);
    let mut heads = vec![holder];
    for o in others {
        let turn = (dir(*o) - dir(holder)).to_degrees();
        let turn = (turn + 540.0).rem_euclid(360.0) - 180.0;
        if turn.abs() < 40.0 && ((o.0 - eye.0).powi(2) + (o.2 - eye.2).powi(2)).sqrt() < 4.0 {
            heads.push(*o);
        }
    }
    frame(eye, &heads, size, aspect)
}

/// Субтитр: текст и доля реплики `[от, до)`, когда он виден.
#[derive(Debug, Clone, PartialEq)]
pub struct Subtitle {
    pub text: String,
    pub from: f32,
    pub to: f32,
}

/// Разбить реплику на куски не длиннее `max` знаков, по словам и по концам
/// фраз. Куски ровные: последнее слово не остаётся на экране в одиночку.
/// Время куска — пропорционально его длине.
pub fn subtitles(text: &str, max: usize) -> Vec<Subtitle> {
    let mut parts = pieces(text, max);
    for limit in (max / 2..max).rev() {
        let tighter = pieces(text, limit);
        if tighter.len() > parts.len() {
            break;
        }
        if tighter.iter().all(|p| p.chars().count() <= max) {
            parts = tighter;
        }
    }
    let total: usize = parts.iter().map(|p| p.chars().count()).sum();
    let mut at = 0usize;
    parts
        .into_iter()
        .map(|text| {
            let n = text.chars().count();
            let from = at as f32 / total.max(1) as f32;
            at += n;
            Subtitle { text, from, to: at as f32 / total.max(1) as f32 }
        })
        .collect()
}

fn pieces(text: &str, max: usize) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > max {
            parts.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
        // Конец фразы: новый кусок, если этот уже не совсем короткий.
        if w.ends_with(['.', '!', '?', '…']) && cur.chars().count() * 3 >= max {
            parts.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts
}

/// Ждать, пока человек договорит: услышать его голос и потом тишину.
/// Слушает с начала записи или с конца прошлой реплики Claude, даже если
/// следующая ещё не готова: короткая фраза не потеряется.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PauseGate {
    heard: bool,
    quiet: f32,
    waited: f32,
}

impl PauseGate {
    /// Сколько тишины считать паузой.
    pub const QUIET: f32 = 0.7;
    /// Если человек так и не заговорил, дольше не ждём.
    pub const LIMIT: f32 = 30.0;

    /// Шаг `dt` секунд; `voice` — слышно ли сейчас человека.
    /// `true` — можно говорить.
    pub fn step(&mut self, voice: bool, dt: f32) -> bool {
        self.waited += dt;
        if voice {
            self.heard = true;
            self.quiet = 0.0;
        } else {
            self.quiet += dt;
        }
        self.open()
    }

    /// Можно ли говорить.
    pub fn open(&self) -> bool {
        if self.heard { self.quiet >= Self::QUIET } else { self.waited >= Self::LIMIT }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: f32 = 9.0 / 16.0;

    #[test]
    fn bigger_shot_needs_wider_angle() {
        let head = [(0.0, 1.4, 0.0)];
        let eye = (0.0, 1.4, 3.0);
        let f = |s| frame(eye, &head, s, V).unwrap().fov;
        assert!(f(ShotSize::Close) < f(ShotSize::Medium));
        assert!(f(ShotSize::Medium) < f(ShotSize::Wide));
        assert!(frame(eye, &[], ShotSize::Close, V).is_none());
    }

    #[test]
    fn both_heads_fit_the_vertical_frame() {
        let eye = (0.5, 1.4, 4.0);
        let heads = [(-0.7, 1.4, 0.0), (0.9, 1.2, 0.3)];
        for size in [ShotSize::Close, ShotSize::Medium, ShotSize::Wide] {
            let f = frame(eye, &heads, size, V).unwrap();
            let half = (f.fov / 2.0).to_radians().tan() * V;
            let look = (f.target.0 - eye.0, f.target.2 - eye.2);
            let n = (look.0 * look.0 + look.1 * look.1).sqrt();
            for h in heads {
                let d = (h.0 - eye.0, h.2 - eye.2);
                let depth = (d.0 * look.0 + d.1 * look.1) / n;
                let side = (d.0 * -look.1 + d.1 * look.0) / n;
                assert!((side / depth).abs() < half, "{size:?}: {h:?} за краем кадра");
            }
        }
    }

    #[test]
    fn flying_camera_stays_out_of_walls() {
        let head = (0.0, 1.4, 0.0);
        let far = |p: V3| (p.0 * p.0 + p.2 * p.2).sqrt();
        let open = fly_eye(head, (0.0, 1.0), ShotSize::Wide, |_, d| d);
        assert!((far(open) - ShotSize::Wide.fly_distance()).abs() < 0.01 && open.2 > 0.0);
        let room = fly_eye(head, (0.0, 1.0), ShotSize::Wide, |_, _| 0.9);
        assert!((far(room) - 0.9).abs() < 0.01);
    }

    #[test]
    fn selfie_takes_a_friend_only_if_they_stand_close() {
        let (eye, me) = ((0.0, 1.35, 0.7), (0.0, 1.35, 0.0));
        let alone = selfie(eye, me, &[], ShotSize::Close, V).unwrap();
        let behind = selfie(eye, me, &[(0.6, 1.35, -1.2)], ShotSize::Close, V).unwrap();
        assert!(behind.target.0 > alone.target.0, "кадр сдвинулся к другу");
        let away = selfie(eye, me, &[(3.0, 1.35, 1.0)], ShotSize::Close, V).unwrap();
        assert_eq!(away, alone);
    }

    #[test]
    fn subtitles_cover_the_whole_line() {
        let s = subtitles("Привет! Я Claude. Сижу у костра и веду камеру, а Алексей рассказывает про игру.", 34);
        assert!(s.len() >= 3);
        assert!(s.iter().all(|p| p.text.chars().count() <= 34), "{s:?}");
        assert_eq!(s[0].from, 0.0);
        assert!((s.last().unwrap().to - 1.0).abs() < 1e-6);
        assert!(s.windows(2).all(|w| w[0].to == w[1].from));
        assert!(subtitles("  ", 30).is_empty());
        let s = subtitles("Приходите ещё. К следующему разу что-нибудь построим!", 44);
        assert!(s.iter().all(|p| p.text.chars().count() > 12), "{s:?}");
    }

    #[test]
    fn gate_opens_after_speech_then_silence() {
        let mut g = PauseGate::default();
        for _ in 0..20 {
            assert!(!g.step(false, 0.1), "человек ещё не говорил");
        }
        assert!(!g.step(true, 0.1));
        for _ in 0..6 {
            assert!(!g.step(false, 0.1));
        }
        assert!(g.step(false, 0.15));
        let mut silent = PauseGate::default();
        assert!(silent.step(false, PauseGate::LIMIT + 0.1));
        let mut long = PauseGate::default();
        assert!(!long.step(true, 100.0), "долгий рассказ не перебиваем");
    }
}
