//! Timeline: какие шаги запускать в момент `t` и насколько выполнены длинные.
//!
//! Плеер каждый кадр вызывает [`Timeline::advance`] с текущим временем сцены:
//! получает шаги, которые пора начать (ровно один раз каждый), а для длинных
//! действий спрашивает [`Timeline::progress`] (0.0..=1.0).

use crate::scenario::{Scenario, Step};

#[derive(Debug, Clone)]
pub struct Timeline {
    steps: Vec<Step>,
    /// Индекс первого ещё не запущенного шага (шаги отсортированы по `at`).
    next: usize,
    /// Время последнего `advance`.
    now: f32,
}

impl Timeline {
    pub fn new(scenario: &Scenario) -> Self {
        let mut steps = scenario.steps.clone();
        // Стабильная сортировка: при равном `at` сохраняется порядок из файла.
        steps.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self { steps, next: 0, now: 0.0 }
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn now(&self) -> f32 {
        self.now
    }

    /// Перемотать на время `t` и вернуть индексы шагов, которые пора запустить.
    /// Каждый шаг возвращается один раз. Если кадр был длинным,
    /// вернутся все пропущенные шаги по порядку.
    pub fn advance(&mut self, t: f32) -> std::ops::Range<usize> {
        self.now = t;
        let start = self.next;
        while self.next < self.steps.len() && self.steps[self.next].at <= t {
            self.next += 1;
        }
        start..self.next
    }

    /// Шаги, которые запущены, но ещё не закончились в момент `now`.
    pub fn active(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.next).filter(|&i| self.steps[i].end() > self.now)
    }

    /// Прогресс шага в момент `t`: `None`, если шаг ещё не начался;
    /// `1.0` для мгновенных и закончившихся.
    pub fn progress(&self, index: usize, t: f32) -> Option<f32> {
        let step = self.steps.get(index)?;
        if t < step.at {
            return None;
        }
        let d = step.action.duration();
        if d <= 0.0 {
            return Some(1.0);
        }
        Some(((t - step.at) / d).clamp(0.0, 1.0))
    }

    /// Все шаги запущены и закончились.
    pub fn finished(&self) -> bool {
        self.next == self.steps.len() && self.active().next().is_none()
    }

    /// Добавить шаг на ходу (живой режим). Уже запущенные шаги не сдвигаются:
    /// новый встаёт среди ещё не запущенных по времени. Возвращает индекс.
    pub fn push(&mut self, step: Step) -> usize {
        let rest = &self.steps[self.next..];
        let pos = self.next + rest.partition_point(|s| s.at <= step.at);
        self.steps.insert(pos, step);
        pos
    }

    /// Убрать ещё не запущенные шаги (стоп в живом режиме): начатые
    /// доигрывают, новые не начнутся. Возвращает, сколько убрано.
    pub fn drop_pending(&mut self) -> usize {
        let n = self.steps.len() - self.next;
        self.steps.truncate(self.next);
        n
    }

    /// Начать сначала.
    pub fn reset(&mut self) {
        self.next = 0;
        self.now = 0.0;
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Плавный старт и остановка (smoothstep).
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ещё мягче на краях (smootherstep): для камеры — без рывков в начале и в конце.
pub fn smoother(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Появление «с отскоком»: проскакивает чуть дальше цели и возвращается.
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Движение с замахом и доводкой: сначала чуть назад, в конце чуть дальше.
pub fn ease_in_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c2 = 1.70158 * 1.525 * 0.6;
    if t < 0.5 {
        (2.0 * t).powi(2) * ((c2 + 1.0) * 2.0 * t - c2) / 2.0
    } else {
        ((2.0 * t - 2.0).powi(2) * ((c2 + 1.0) * (t * 2.0 - 2.0) + c2) + 2.0) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::Action;

    fn scenario() -> Scenario {
        Scenario::from_ron(
            r#"Scenario(title: "t", actors: ["a"], steps: [
                (at: 2.0, actor: "a", action: MoveTo(x: 1.0, y: 0.0, z: 0.0, duration: 2.0)),
                (at: 0.0, actor: "a", action: Say(text: "привет", duration: 1.0)),
                (at: 2.0, actor: "scene", action: SpawnCards(titles: ["x"])),
                (at: 5.0, actor: "scene", action: ShowSceneInScene),
            ])"#,
        )
        .unwrap()
    }

    #[test]
    fn steps_are_sorted_by_time_stably() {
        let tl = Timeline::new(&scenario());
        let names: Vec<_> = tl.steps().iter().map(|s| s.action.name()).collect();
        assert_eq!(names, ["Say", "MoveTo", "SpawnCards", "ShowSceneInScene"]);
    }

    #[test]
    fn each_step_fires_once_at_its_time() {
        let mut tl = Timeline::new(&scenario());
        assert_eq!(tl.advance(0.0), 0..1); // Say при t = 0
        assert_eq!(tl.advance(0.5), 1..1); // ничего нового
        assert_eq!(tl.advance(1.99), 1..1);
        assert_eq!(tl.advance(2.0), 1..3); // MoveTo и SpawnCards вместе
        assert_eq!(tl.advance(2.0), 3..3); // повторный кадр ничего не запускает
        assert_eq!(tl.advance(10.0), 3..4);
        assert_eq!(tl.advance(11.0), 4..4);
    }

    #[test]
    fn long_frame_fires_all_skipped_steps() {
        let mut tl = Timeline::new(&scenario());
        assert_eq!(tl.advance(100.0), 0..4);
    }

    #[test]
    fn progress_of_long_action() {
        let tl = Timeline::new(&scenario());
        let mv = 1; // MoveTo: at 2.0, duration 2.0
        assert_eq!(tl.progress(mv, 1.0), None);
        assert_eq!(tl.progress(mv, 2.0), Some(0.0));
        assert_eq!(tl.progress(mv, 3.0), Some(0.5));
        assert_eq!(tl.progress(mv, 4.0), Some(1.0));
        assert_eq!(tl.progress(mv, 9.0), Some(1.0));
    }

    #[test]
    fn instant_action_is_done_immediately() {
        let tl = Timeline::new(&scenario());
        assert_eq!(tl.progress(2, 2.0), Some(1.0)); // SpawnCards
        assert_eq!(tl.progress(99, 2.0), None);
    }

    #[test]
    fn active_lists_running_long_actions() {
        let mut tl = Timeline::new(&scenario());
        tl.advance(0.5);
        assert_eq!(tl.active().collect::<Vec<_>>(), [0]); // Say ещё идёт
        tl.advance(3.0);
        assert_eq!(tl.active().collect::<Vec<_>>(), [1]); // Say кончилась, MoveTo идёт
        tl.advance(4.5);
        assert!(tl.active().next().is_none());
        assert!(!tl.finished()); // ShowSceneInScene ещё впереди
        tl.advance(5.0);
        assert!(tl.finished());
    }

    #[test]
    fn reset_starts_over() {
        let mut tl = Timeline::new(&scenario());
        tl.advance(100.0);
        tl.reset();
        assert_eq!(tl.advance(0.0), 0..1);
    }

    #[test]
    fn easing_and_lerp() {
        assert_eq!(lerp(2.0, 4.0, 0.5), 3.0);
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert_eq!(ease_in_out(0.5), 0.5);
        assert!(ease_in_out(0.1) < 0.1); // медленный старт
        assert_eq!(ease_in_out(2.0), 1.0);
        for f in [smoother, ease_out_back, ease_in_out_back] {
            assert!(f(0.0).abs() < 1e-5 && (f(1.0) - 1.0).abs() < 1e-5);
        }
        assert!(smoother(0.1) < ease_in_out(0.1));
        assert!(ease_out_back(0.7) > 1.0); // отскок за цель
        assert!(ease_in_out_back(0.1) < 0.0); // замах назад
        assert!(ease_in_out_back(0.9) > 1.0); // доводка
    }

    #[test]
    fn say_default_duration_is_used() {
        let s = Scenario::from_ron(
            r#"Scenario(title: "t", actors: ["a"], steps: [(at: 1.0, actor: "a", action: Say(text: "x"))])"#,
        )
        .unwrap();
        let tl = Timeline::new(&s);
        let half = 1.0 + Action::DEFAULT_SAY_SECONDS / 2.0;
        assert_eq!(tl.progress(0, half), Some(0.5));
    }

    #[test]
    fn drop_pending_keeps_started_steps() {
        let s = Scenario::from_ron(
            r#"Scenario(title: "t", actors: ["a"], steps: [
                (at: 0.0, actor: "a", action: Say(text: "x", duration: 2.0)),
                (at: 1.0, actor: "a", action: Say(text: "y")),
                (at: 3.0, actor: "a", action: Say(text: "z")),
            ])"#,
        )
        .unwrap();
        let mut tl = Timeline::new(&s);
        tl.advance(0.5);
        assert_eq!(tl.drop_pending(), 2);
        assert_eq!(tl.steps().len(), 1);
        assert_eq!(tl.progress(0, 1.0), Some(0.5));
        assert!(tl.advance(5.0).is_empty());
    }
}
