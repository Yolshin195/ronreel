//! Скелет блочного человечка и жесты — чистая математика без Bevy.
//!
//! Поза — углы поворота каждого сустава (градусы вокруг X, Y, Z).
//! Человечек смотрит в +Z (на камеру), руки и ноги висят вдоль −Y.
//! - поворот плеча вокруг X отрицательный — рука вперёд;
//!   вокруг Z: левое плечо отрицательный, правое положительный — рука в сторону/вверх;
//! - локоть и колено: локоть вокруг X отрицательный — предплечье вперёд,
//!   колено положительный — голень назад;
//! - шея вокруг X положительный — кивок вниз, вокруг Y — поворот головы.

use serde::{Deserialize, Serialize};

use crate::look::Paint;

pub type Euler = (f32, f32, f32);

/// Суставы. Имена (`Joint::name`) используются в `attach` у частей актёра.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Joint {
    Spine,
    Neck,
    ShoulderL,
    ElbowL,
    ShoulderR,
    ElbowR,
    HipL,
    KneeL,
    HipR,
    KneeR,
}

impl Joint {
    pub const ALL: [Joint; 10] = [
        Joint::Spine,
        Joint::Neck,
        Joint::ShoulderL,
        Joint::ElbowL,
        Joint::ShoulderR,
        Joint::ElbowR,
        Joint::HipL,
        Joint::KneeL,
        Joint::HipR,
        Joint::KneeR,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Joint::Spine => "spine",
            Joint::Neck => "neck",
            Joint::ShoulderL => "shoulder_l",
            Joint::ElbowL => "elbow_l",
            Joint::ShoulderR => "shoulder_r",
            Joint::ElbowR => "elbow_r",
            Joint::HipL => "hip_l",
            Joint::KneeL => "knee_l",
            Joint::HipR => "hip_r",
            Joint::KneeR => "knee_r",
        }
    }

    pub fn from_name(name: &str) -> Option<Joint> {
        Joint::ALL.into_iter().find(|j| j.name() == name)
    }

    fn index(self) -> usize {
        Joint::ALL.iter().position(|j| *j == self).unwrap()
    }
}

/// Внешний вид человечка (цвета sRGB 0..1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HumanoidLook {
    #[serde(default = "skin")]
    pub skin: Paint,
    #[serde(default = "shirt")]
    pub shirt: Paint,
    #[serde(default = "pants")]
    pub pants: Paint,
    #[serde(default = "shoes")]
    pub shoes: Paint,
    #[serde(default = "hair")]
    pub hair: Paint,
}

fn skin() -> Paint { Paint::Rgb(0.9, 0.75, 0.62) }
fn shirt() -> Paint { Paint::Rgb(0.25, 0.4, 0.8) }
fn pants() -> Paint { Paint::Rgb(0.2, 0.22, 0.3) }
fn shoes() -> Paint { Paint::Rgb(0.12, 0.12, 0.14) }
fn hair() -> Paint { Paint::Rgb(0.3, 0.2, 0.12) }

impl HumanoidLook {
    /// Цвета для подстановки палитры.
    pub fn paints_mut(&mut self) -> [(&'static str, &mut Paint); 5] {
        [
            ("skin", &mut self.skin),
            ("shirt", &mut self.shirt),
            ("pants", &mut self.pants),
            ("shoes", &mut self.shoes),
            ("hair", &mut self.hair),
        ]
    }
}

impl Default for HumanoidLook {
    fn default() -> Self {
        Self { skin: skin(), shirt: shirt(), pants: pants(), shoes: shoes(), hair: hair() }
    }
}

/// Скелет актёра.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Rig {
    /// Блочный человечек с суставами (плечи, локти, бёдра, колени, шея).
    Humanoid(HumanoidLook),
}

/// Настроение актёра: человечек меняет осанку, куб — цвет свечения.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mood {
    #[default]
    Neutral,
    Happy,
    Sad,
    Thinking,
    Surprised,
    Angry,
}

impl Mood {
    pub fn parse(s: &str) -> Option<Mood> {
        Some(match s.to_lowercase().as_str() {
            "neutral" | "calm" => Mood::Neutral,
            "happy" | "joy" => Mood::Happy,
            "sad" => Mood::Sad,
            "thinking" | "think" => Mood::Thinking,
            "surprised" | "surprise" => Mood::Surprised,
            "angry" | "anger" => Mood::Angry,
            _ => return None,
        })
    }
}

/// Осанка по настроению поверх позы.
pub fn mood(base: &Pose, mood: Mood, t: f32) -> Pose {
    let mut p = *base;
    let add = |p: &mut Pose, j: Joint, d: Euler| {
        let (x, y, z) = p.get(j);
        p.set(j, (x + d.0, y + d.1, z + d.2));
    };
    match mood {
        Mood::Neutral => {}
        Mood::Happy => {
            let b = (t * 5.0).sin() * 3.0;
            add(&mut p, Joint::Neck, (-6.0 + b, 0.0, 0.0));
            add(&mut p, Joint::Spine, (-3.0, 0.0, 0.0));
            add(&mut p, Joint::ShoulderL, (0.0, 0.0, -12.0));
            add(&mut p, Joint::ShoulderR, (0.0, 0.0, 12.0));
        }
        Mood::Sad => {
            add(&mut p, Joint::Neck, (22.0, 0.0, 0.0));
            add(&mut p, Joint::Spine, (10.0, 0.0, 0.0));
            add(&mut p, Joint::ShoulderL, (8.0, 0.0, 4.0));
            add(&mut p, Joint::ShoulderR, (8.0, 0.0, -4.0));
        }
        Mood::Thinking => {
            add(&mut p, Joint::Neck, (-8.0, 12.0, 6.0));
            p.set(Joint::ShoulderR, (-45.0, 0.0, 10.0));
            p.set(Joint::ElbowR, (-115.0, 0.0, 0.0));
        }
        Mood::Surprised => {
            add(&mut p, Joint::Neck, (-10.0, 0.0, 0.0));
            add(&mut p, Joint::Spine, (-6.0, 0.0, 0.0));
            p.set(Joint::ShoulderL, (-20.0, 0.0, -55.0));
            p.set(Joint::ShoulderR, (-20.0, 0.0, 55.0));
        }
        Mood::Angry => {
            add(&mut p, Joint::Neck, (8.0, 0.0, 0.0));
            p.set(Joint::ShoulderL, (0.0, 0.0, -35.0));
            p.set(Joint::ShoulderR, (0.0, 0.0, 35.0));
            p.set(Joint::ElbowL, (0.0, 0.0, 95.0));
            p.set(Joint::ElbowR, (0.0, 0.0, -95.0));
        }
    }
    p
}

impl GestureKind {
    pub fn parse(s: &str) -> Option<GestureKind> {
        Some(match s.to_lowercase().replace(['_', '-', ' '], "").as_str() {
            "wave" => GestureKind::Wave,
            "shrug" => GestureKind::Shrug,
            "nod" => GestureKind::Nod,
            "point" => GestureKind::Point,
            "celebrate" => GestureKind::Celebrate,
            "think" => GestureKind::Think,
            "pushaside" => GestureKind::PushAside,
            "stretch" => GestureKind::Stretch,
            _ => return None,
        })
    }
}

/// Поза актёра: стоит или сидит.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stance {
    #[default]
    Stand,
    /// Сидит: бёдра вперёд, голени вниз. Точка актёра — под тазом на полу
    /// перед сиденьем, высота сиденья задаётся положением актёра.
    Sit,
}

/// Сидячая поза поверх `base`: ноги согнуты, корпус чуть вперёд.
pub fn sit(base: &Pose) -> Pose {
    let mut p = *base;
    for (hip, knee) in [(Joint::HipL, Joint::KneeL), (Joint::HipR, Joint::KneeR)] {
        p.set(hip, (-88.0, 0.0, 0.0));
        p.set(knee, (86.0, 0.0, 0.0));
    }
    let (x, y, z) = p.get(Joint::Spine);
    p.set(Joint::Spine, (x + 6.0, y, z));
    p
}

/// Держит телефон правой рукой: на фронталку — рука вытянута вперёд и вверх,
/// на основную камеру — согнута перед грудью, а голова чуть склонена к экрану.
pub fn hold(base: &Pose, front: bool) -> Pose {
    let mut p = *base;
    if front {
        p.set(Joint::ShoulderR, (-108.0, 0.0, 6.0));
        p.set(Joint::ElbowR, (-6.0, 0.0, 0.0));
    } else {
        p.set(Joint::ShoulderR, (-78.0, 0.0, -4.0));
        p.set(Joint::ElbowR, (-40.0, 0.0, 0.0));
        let (x, y, z) = p.get(Joint::Neck);
        p.set(Joint::Neck, (x + 6.0, y, z));
    }
    p
}

/// Жесты для действия `Gesture`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GestureKind {
    /// Машет правой рукой.
    Wave,
    /// Разводит руками («ну не знаю»).
    Shrug,
    /// Кивает два раза.
    Nod,
    /// Показывает правой рукой вверх и в сторону.
    Point,
    /// Обе руки вверх — радость.
    Celebrate,
    /// Рука у подбородка — думает.
    Think,
    /// Неловко отодвигает что-то обеими руками в сторону.
    PushAside,
    /// Потягивается: руки вверх, корпус назад (устал).
    Stretch,
}

impl GestureKind {
    pub fn default_duration(self) -> f32 {
        match self {
            GestureKind::Wave => 1.6,
            GestureKind::Shrug => 1.4,
            GestureKind::Nod => 1.0,
            GestureKind::Point => 1.5,
            GestureKind::Celebrate => 1.8,
            GestureKind::Think => 2.0,
            GestureKind::PushAside => 1.4,
            GestureKind::Stretch => 2.2,
        }
    }
}

/// Поза: углы всех суставов.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose(pub [Euler; 10]);

impl Pose {
    pub fn get(&self, j: Joint) -> Euler {
        self.0[j.index()]
    }

    pub fn set(&mut self, j: Joint, e: Euler) {
        self.0[j.index()] = e;
    }

    /// Плавный переход к `other` с весом `k` (0 — self, 1 — other).
    pub fn blend(&self, other: &Pose, k: f32) -> Pose {
        let k = k.clamp(0.0, 1.0);
        let mut out = *self;
        for (o, (a, b)) in out.0.iter_mut().zip(self.0.iter().zip(other.0.iter())) {
            *o = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k);
        }
        out
    }
}

fn s(x: f32) -> f32 {
    x.sin()
}

/// Стоит и дышит: лёгкое покачивание, руки чуть в стороны.
pub fn idle(t: f32) -> Pose {
    let mut p = Pose([(0.0, 0.0, 0.0); 10]);
    p.set(Joint::Spine, (1.5 * s(t * 1.6), 0.0, 0.0));
    p.set(Joint::Neck, (0.0, 4.0 * s(t * 0.5), 0.0));
    p.set(Joint::ShoulderL, (0.0, 0.0, -3.0 + 2.0 * s(t * 1.1)));
    p.set(Joint::ShoulderR, (0.0, 0.0, 3.0 - 2.0 * s(t * 1.1)));
    p.set(Joint::ElbowL, (-8.0, 0.0, 0.0));
    p.set(Joint::ElbowR, (-8.0, 0.0, 0.0));
    p
}

/// Говорит: руки жестикулируют в такт, голова покачивается.
/// `seed` (номер реплики) делает каждую реплику немного другой.
pub fn talk(t: f32, seed: f32) -> Pose {
    let mut p = idle(t);
    let a = t * 3.1 + seed * 1.3;
    let b = t * 2.3 + seed * 2.1;
    p.set(Joint::ShoulderR, (-28.0 - 12.0 * s(a), 0.0, 14.0 + 4.0 * s(b)));
    p.set(Joint::ElbowR, (-55.0 - 18.0 * s(a + 0.7), 0.0, 0.0));
    p.set(Joint::ShoulderL, (-14.0 - 9.0 * s(b), 0.0, -10.0 - 4.0 * s(a)));
    p.set(Joint::ElbowL, (-38.0 - 12.0 * s(b + 0.9), 0.0, 0.0));
    p.set(Joint::Neck, (4.0 * s(t * 4.2), 7.0 * s(t * 1.3 + seed), 2.0 * s(t * 2.0)));
    p
}

/// Шаг: ноги и руки идут в противофазе. `phase` — фаза шага в радианах.
pub fn walk(base: &Pose, phase: f32) -> Pose {
    let mut p = *base;
    let sw = s(phase);
    p.set(Joint::HipL, (-28.0 * sw, 0.0, 0.0));
    p.set(Joint::HipR, (28.0 * sw, 0.0, 0.0));
    p.set(Joint::KneeL, (35.0 * (-sw).max(0.0) + 5.0, 0.0, 0.0));
    p.set(Joint::KneeR, (35.0 * sw.max(0.0) + 5.0, 0.0, 0.0));
    let (lx, ly, lz) = base.get(Joint::ShoulderL);
    let (rx, ry, rz) = base.get(Joint::ShoulderR);
    p.set(Joint::ShoulderL, (lx + 22.0 * sw, ly, lz));
    p.set(Joint::ShoulderR, (rx - 22.0 * sw, ry, rz));
    p
}

/// Плавный вход и выход жеста: 0 в начале и в конце, 1 в середине.
pub fn envelope(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    let edge = 0.18;
    let k = if p < edge { p / edge } else if p > 1.0 - edge { (1.0 - p) / edge } else { 1.0 };
    k * k * (3.0 - 2.0 * k)
}

/// Поза жеста поверх `base`. `progress` 0..1, `t` — время сцены.
pub fn gesture(base: &Pose, g: GestureKind, progress: f32, t: f32) -> Pose {
    let mut p = *base;
    match g {
        GestureKind::Wave => {
            // Плечо в сторону-вверх, предплечье вверх и машет: ладонь рядом
            // с головой, а не в ней (голова у персонажа крупная).
            p.set(Joint::ShoulderR, (-10.0, 0.0, 110.0));
            p.set(Joint::ElbowR, (0.0, 0.0, 45.0 + 22.0 * s(t * 11.0)));
            p.set(Joint::Neck, (0.0, 8.0, -6.0));
        }
        GestureKind::Shrug => {
            p.set(Joint::ShoulderL, (-25.0, 0.0, -38.0));
            p.set(Joint::ShoulderR, (-25.0, 0.0, 38.0));
            p.set(Joint::ElbowL, (-75.0, 0.0, 0.0));
            p.set(Joint::ElbowR, (-75.0, 0.0, 0.0));
            p.set(Joint::Neck, (0.0, 0.0, 10.0));
        }
        GestureKind::Nod => {
            let (_, y, z) = base.get(Joint::Neck);
            let x = 16.0 * (0.5 - 0.5 * (progress * std::f32::consts::TAU * 2.0).cos());
            p.set(Joint::Neck, (x, y, z));
        }
        GestureKind::Point => {
            // Правой рукой вверх и в сторону (туда в кадре появляются карточки).
            p.set(Joint::ShoulderR, (-35.0, 0.0, 110.0));
            p.set(Joint::ElbowR, (0.0, 0.0, 8.0));
            p.set(Joint::Neck, (-10.0, 18.0, 0.0));
        }
        GestureKind::Celebrate => {
            let w = 10.0 * s(t * 8.0);
            // Руки вверх буквой V, мимо крупной головы.
            p.set(Joint::ShoulderL, (0.0, 0.0, -135.0 + w));
            p.set(Joint::ShoulderR, (0.0, 0.0, 135.0 - w));
            p.set(Joint::ElbowL, (0.0, 0.0, 10.0));
            p.set(Joint::ElbowR, (0.0, 0.0, -10.0));
            p.set(Joint::Neck, (-12.0, 0.0, 0.0));
        }
        GestureKind::Think => {
            p.set(Joint::ShoulderR, (-45.0, 0.0, 10.0));
            p.set(Joint::ElbowR, (-115.0, 0.0, 0.0));
            p.set(Joint::ShoulderL, (-30.0, 0.0, -12.0));
            p.set(Joint::ElbowL, (-95.0, 0.0, 0.0));
            p.set(Joint::Neck, (-10.0, 14.0, 4.0));
        }
        GestureKind::PushAside => {
            // Руки вперёд и мах из стороны в сторону, корпус следом.
            let sweep = 45.0 - 90.0 * (progress.clamp(0.0, 1.0));
            p.set(Joint::ShoulderL, (-55.0, 0.0, sweep - 10.0));
            p.set(Joint::ShoulderR, (-55.0, 0.0, sweep + 10.0));
            p.set(Joint::ElbowL, (-25.0, 0.0, 0.0));
            p.set(Joint::ElbowR, (-25.0, 0.0, 0.0));
            p.set(Joint::Spine, (4.0, sweep * 0.4, 0.0));
            p.set(Joint::Neck, (6.0, -sweep * 0.3, 0.0));
        }
        GestureKind::Stretch => {
            // Руки вверх над головой, локти чуть согнуты, голова назад.
            let w = 6.0 * s(t * 3.0);
            p.set(Joint::ShoulderL, (-10.0, 0.0, -150.0 + w));
            p.set(Joint::ShoulderR, (-10.0, 0.0, 150.0 - w));
            p.set(Joint::ElbowL, (0.0, 0.0, 35.0));
            p.set(Joint::ElbowR, (0.0, 0.0, -35.0));
            p.set(Joint::Spine, (-10.0, 0.0, 0.0));
            p.set(Joint::Neck, (-18.0, 0.0, 0.0));
        }
    }
    base.blend(&p, envelope(progress))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joint_names_round_trip() {
        for j in Joint::ALL {
            assert_eq!(Joint::from_name(j.name()), Some(j));
        }
        assert_eq!(Joint::from_name("tail"), None);
    }

    #[test]
    fn gestures_start_and_end_at_base() {
        let base = idle(1.0);
        for g in [GestureKind::Wave, GestureKind::Shrug, GestureKind::Nod, GestureKind::Point, GestureKind::Celebrate, GestureKind::Think, GestureKind::PushAside] {
            assert_eq!(gesture(&base, g, 0.0, 1.0), base, "{g:?} в начале");
            assert_eq!(gesture(&base, g, 1.0, 1.0), base, "{g:?} в конце");
        }
    }

    #[test]
    fn wave_raises_right_arm() {
        let base = idle(0.0);
        let p = gesture(&base, GestureKind::Wave, 0.5, 0.0);
        assert!(p.get(Joint::ShoulderR).2 > 100.0);
        assert_eq!(p.get(Joint::ShoulderL), base.get(Joint::ShoulderL));
    }

    #[test]
    fn nod_tilts_head_down() {
        let base = idle(0.0);
        let p = gesture(&base, GestureKind::Nod, 0.25, 0.0);
        assert!(p.get(Joint::Neck).0 > 10.0);
    }

    #[test]
    fn walk_moves_legs_in_opposite_directions() {
        let p = walk(&idle(0.0), std::f32::consts::FRAC_PI_2);
        assert!(p.get(Joint::HipL).0 < -20.0 && p.get(Joint::HipR).0 > 20.0);
    }

    #[test]
    fn talk_varies_by_seed() {
        assert_ne!(talk(1.0, 0.0), talk(1.0, 3.0));
    }

    #[test]
    fn envelope_shape() {
        assert_eq!(envelope(0.0), 0.0);
        assert_eq!(envelope(0.5), 1.0);
        assert_eq!(envelope(1.0), 0.0);
        assert!(envelope(0.05) > 0.0 && envelope(0.05) < 1.0);
    }
}
