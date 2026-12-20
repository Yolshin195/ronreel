//! Предметы-«недоделки» для свалки идей: каждый собран из примитивов.
//! Чистые данные (части как `Object`), сцена рисует их как обычные объекты.

use serde::{Deserialize, Serialize};

use crate::set::{Object, Shape, V3};

/// Вид предмета в куче.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropKind {
    /// Калькулятор и монеты (бухгалтерия, деньги).
    Calculator,
    /// Свиток с картой (игры, квесты, путешествия).
    Scroll,
    /// Толстая книга (журнал, заметки, документация).
    Book,
    /// Будильник (таймеры, время).
    AlarmClock,
    /// Плата с проводами (железо, ESP32).
    Board,
    /// Маленький призрак (переводчик ghost и всё «призрачное»).
    Ghost,
    /// Стопка кассет (видео, аниме, музыка).
    Tapes,
    /// Картонная коробка (всё остальное).
    Crate,
}

/// Предмет в куче: подпись и вид.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PileItem {
    pub title: String,
    pub prop: PropKind,
}

fn part(shape: Shape, color: V3, position: V3) -> Object {
    Object {
        name: String::new(),
        model: None,
        shape,
        color: color.into(),
        emissive: None,
        position,
        rotation: (0.0, 0.0, 0.0),
        scale: (1.0, 1.0, 1.0),
        attach: None,
        fit: true,
    }
}

fn glow(mut o: Object, e: V3) -> Object {
    o.emissive = Some(e);
    o
}

fn rot(mut o: Object, r: V3) -> Object {
    o.rotation = r;
    o
}

/// Части предмета относительно его точки на полу (низ предмета на y = 0).
pub fn prop_parts(kind: PropKind) -> Vec<Object> {
    use Shape::*;
    let b = |x, y, z| Box { x, y, z };
    match kind {
        PropKind::Calculator => {
            let mut v = vec![
                part(b(0.3, 0.06, 0.4), (0.22, 0.24, 0.28), (0.0, 0.03, 0.0)),
                glow(part(b(0.24, 0.012, 0.08), (0.5, 0.8, 0.5), (0.0, 0.066, -0.13)), (0.3, 0.9, 0.4)),
            ];
            for i in 0..3 {
                for k in 0..3 {
                    v.push(part(b(0.06, 0.02, 0.05), (0.85, 0.85, 0.8), (-0.08 + 0.08 * i as f32, 0.07, -0.02 + 0.07 * k as f32)));
                }
            }
            for (i, (x, z)) in [(0.25, 0.1), (0.25, 0.1), (0.3, -0.05)].into_iter().enumerate() {
                let y = if i == 1 { 0.03 } else { 0.01 };
                v.push(part(Cylinder { radius: 0.05, height: 0.02 }, (0.95, 0.78, 0.25), (x, y, z)));
            }
            v
        }
        PropKind::Scroll => vec![
            part(b(0.46, 0.01, 0.32), (0.92, 0.84, 0.62), (0.0, 0.005, 0.0)),
            rot(part(Cylinder { radius: 0.05, height: 0.36 }, (0.85, 0.75, 0.52), (-0.24, 0.05, 0.0)), (90.0, 0.0, 0.0)),
            rot(part(Cylinder { radius: 0.04, height: 0.36 }, (0.85, 0.75, 0.52), (0.24, 0.04, 0.0)), (90.0, 0.0, 0.0)),
            part(b(0.2, 0.012, 0.02), (0.55, 0.4, 0.25), (-0.02, 0.012, 0.05)),
            part(b(0.02, 0.012, 0.14), (0.55, 0.4, 0.25), (0.08, 0.012, -0.02)),
            rot(part(b(0.08, 0.014, 0.018), (0.85, 0.15, 0.15), (0.12, 0.013, -0.08)), (0.0, 45.0, 0.0)),
            rot(part(b(0.08, 0.014, 0.018), (0.85, 0.15, 0.15), (0.12, 0.013, -0.08)), (0.0, -45.0, 0.0)),
        ],
        PropKind::Book => vec![
            part(b(0.36, 0.16, 0.46), (0.55, 0.12, 0.14), (0.0, 0.08, 0.0)),
            part(b(0.34, 0.13, 0.43), (0.96, 0.93, 0.84), (0.015, 0.08, 0.0)),
            part(b(0.02, 0.17, 0.47), (0.45, 0.1, 0.12), (-0.18, 0.08, 0.0)),
            part(b(0.1, 0.012, 0.1), (0.95, 0.78, 0.25), (0.02, 0.166, 0.0)),
        ],
        PropKind::AlarmClock => vec![
            rot(part(Cylinder { radius: 0.15, height: 0.08 }, (0.8, 0.15, 0.15), (0.0, 0.19, 0.0)), (90.0, 0.0, 0.0)),
            rot(part(Cylinder { radius: 0.12, height: 0.01 }, (0.97, 0.97, 0.95), (0.0, 0.19, 0.041)), (90.0, 0.0, 0.0)),
            part(b(0.012, 0.09, 0.006), (0.1, 0.1, 0.1), (0.0, 0.225, 0.048)),
            rot(part(b(0.012, 0.06, 0.006), (0.1, 0.1, 0.1), (0.025, 0.2, 0.048)), (0.0, 0.0, -60.0)),
            part(Sphere { radius: 0.06 }, (0.85, 0.75, 0.3), (-0.09, 0.34, 0.0)),
            part(Sphere { radius: 0.06 }, (0.85, 0.75, 0.3), (0.09, 0.34, 0.0)),
            rot(part(b(0.03, 0.08, 0.03), (0.2, 0.2, 0.2), (-0.09, 0.04, 0.0)), (0.0, 0.0, 20.0)),
            rot(part(b(0.03, 0.08, 0.03), (0.2, 0.2, 0.2), (0.09, 0.04, 0.0)), (0.0, 0.0, -20.0)),
        ],
        PropKind::Board => vec![
            part(b(0.36, 0.02, 0.2), (0.1, 0.45, 0.2), (0.0, 0.01, 0.0)),
            part(b(0.1, 0.025, 0.1), (0.08, 0.08, 0.1), (0.04, 0.03, 0.0)),
            glow(part(b(0.02, 0.02, 0.02), (0.2, 0.4, 1.0), (-0.12, 0.03, 0.06)), (0.3, 0.6, 3.0)),
            part(b(0.3, 0.012, 0.02), (0.7, 0.7, 0.7), (0.0, 0.026, -0.085)),
            rot(part(Cylinder { radius: 0.008, height: 0.3 }, (0.85, 0.15, 0.15), (-0.2, 0.06, 0.05)), (0.0, 20.0, 70.0)),
            rot(part(Cylinder { radius: 0.008, height: 0.28 }, (0.95, 0.8, 0.15), (-0.19, 0.08, -0.03)), (0.0, -30.0, 60.0)),
            rot(part(Cylinder { radius: 0.008, height: 0.32 }, (0.15, 0.3, 0.9), (0.2, 0.05, 0.0)), (0.0, 0.0, -75.0)),
        ],
        PropKind::Ghost => vec![
            glow(part(Capsule { radius: 0.12, length: 0.16 }, (0.95, 0.97, 1.0), (0.0, 0.3, 0.0)), (0.35, 0.38, 0.45)),
            glow(part(Sphere { radius: 0.06 }, (0.95, 0.97, 1.0), (-0.07, 0.13, 0.0)), (0.35, 0.38, 0.45)),
            glow(part(Sphere { radius: 0.06 }, (0.95, 0.97, 1.0), (0.07, 0.13, 0.0)), (0.35, 0.38, 0.45)),
            part(Sphere { radius: 0.022 }, (0.05, 0.05, 0.08), (-0.045, 0.36, 0.11)),
            part(Sphere { radius: 0.022 }, (0.05, 0.05, 0.08), (0.045, 0.36, 0.11)),
            part(Sphere { radius: 0.018 }, (0.05, 0.05, 0.08), (0.0, 0.3, 0.115)),
        ],
        PropKind::Tapes => {
            let mut v = Vec::new();
            for i in 0..3 {
                let y = 0.025 + 0.052 * i as f32;
                let mut t = part(b(0.3, 0.05, 0.19), (0.1, 0.1, 0.12), (0.01 * i as f32, y, 0.0));
                t.rotation = (0.0, -12.0 + 9.0 * i as f32, 0.0);
                let mut l = part(b(0.2, 0.052, 0.08), (0.95, 0.95, 0.9), (0.01 * i as f32, y, 0.03));
                l.rotation = t.rotation;
                v.push(t);
                v.push(l);
            }
            v
        }
        PropKind::Crate => vec![
            part(b(0.36, 0.3, 0.36), (0.72, 0.55, 0.35), (0.0, 0.15, 0.0)),
            part(b(0.37, 0.02, 0.06), (0.85, 0.75, 0.55), (0.0, 0.3, 0.0)),
        ],
    }
}

impl PropKind {
    /// Имя модели предмета в библиотеке: `assets/models/prop_<имя>.glb`.
    /// Если файла нет, предмет собирается из фигур.
    pub fn model_name(self) -> &'static str {
        match self {
            PropKind::Calculator => "prop_calculator",
            PropKind::Scroll => "prop_scroll",
            PropKind::Book => "prop_book",
            PropKind::AlarmClock => "prop_alarm_clock",
            PropKind::Board => "prop_board",
            PropKind::Ghost => "prop_ghost",
            PropKind::Tapes => "prop_tapes",
            PropKind::Crate => "prop_crate",
        }
    }
}

/// Габариты предмета (ширина, высота, глубина) с учётом поворотов частей:
/// в эту коробку вписывается модель предмета. Низ — на полу.
pub fn prop_size(kind: PropKind) -> V3 {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in prop_parts(kind) {
        let (hx, hy, hz) = p.shape.half_extents();
        let (rx, ry, rz) = (p.rotation.0.to_radians(), p.rotation.1.to_radians(), p.rotation.2.to_radians());
        for corner in 0..8 {
            let mut v = [
                if corner & 1 == 0 { -hx } else { hx } * p.scale.0,
                if corner & 2 == 0 { -hy } else { hy } * p.scale.1,
                if corner & 4 == 0 { -hz } else { hz } * p.scale.2,
            ];
            // Тот же порядок, что EulerRot::XYZ в Bevy: v' = Rx * Ry * Rz * v.
            let rot = |v: [f32; 3], a: f32, (i, j): (usize, usize)| {
                let (s, c) = a.sin_cos();
                let mut o = v;
                o[i] = c * v[i] - s * v[j];
                o[j] = s * v[i] + c * v[j];
                o
            };
            v = rot(v, rz, (0, 1));
            v = rot(v, ry, (2, 0));
            v = rot(v, rx, (1, 2));
            let pos = [p.position.0, p.position.1, p.position.2];
            for k in 0..3 {
                lo[k] = lo[k].min(pos[k] + v[k]);
                hi[k] = hi[k].max(pos[k] + v[k]);
            }
        }
    }
    (hi[0] - lo[0], hi[1].max(0.0), hi[2] - lo[2])
}

/// Примерная высота предмета (верх самой высокой части), для подписи над ним.
pub fn prop_height(kind: PropKind) -> f32 {
    prop_parts(kind)
        .iter()
        .map(|p| {
            let half = match p.shape {
                Shape::Box { y, .. } => y / 2.0,
                Shape::Sphere { radius } => radius,
                Shape::Capsule { radius, length } => radius + length / 2.0,
                // Лежащий цилиндр (повёрнут на ~90° вокруг X или Z) — по радиусу.
                Shape::Cylinder { radius, height } => {
                    if p.rotation.0.abs() > 45.0 || p.rotation.2.abs() > 45.0 { radius } else { height / 2.0 }
                }
                Shape::Cone { height, .. } => height / 2.0,
                Shape::Plane { .. } => 0.0,
            };
            p.position.1 + half
        })
        .fold(0.0, f32::max)
}

/// Раскладка кучи: точки на полу (x, z), высота подъёма (кладём сверху) и
/// поворот вокруг Y в градусах. Первые предметы — внизу, следующие сверху.
pub fn pile_layout(n: usize) -> Vec<(V3, f32)> {
    let base: [(f32, f32); 6] = [(-0.55, 0.15), (0.0, 0.25), (0.55, 0.1), (-0.3, -0.3), (0.3, -0.35), (0.0, -0.75)];
    let top: [(f32, f32, f32); 4] = [(-0.25, 0.22, -0.05), (0.25, 0.18, -0.1), (0.0, 0.32, -0.35), (0.05, 0.4, 0.05)];
    (0..n)
        .map(|i| {
            let yaw = ((i * 47) % 70) as f32 - 35.0;
            if i < base.len() {
                let (x, z) = base[i];
                ((x, 0.0, z), yaw)
            } else {
                let (x, y, z) = top[(i - base.len()) % top.len()];
                ((x, y, z), yaw)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [PropKind; 8] = [
        PropKind::Calculator,
        PropKind::Scroll,
        PropKind::Book,
        PropKind::AlarmClock,
        PropKind::Board,
        PropKind::Ghost,
        PropKind::Tapes,
        PropKind::Crate,
    ];

    #[test]
    fn every_prop_has_parts_and_stays_small() {
        for k in ALL {
            let parts = prop_parts(k);
            assert!(!parts.is_empty(), "{k:?}");
            for p in &parts {
                let (x, y, z) = p.position;
                assert!(x.abs() < 0.5 && (0.0..0.6).contains(&y) && z.abs() < 0.5, "{k:?}: {:?}", p.position);
            }
        }
    }

    #[test]
    fn prop_heights_are_sane() {
        for k in ALL {
            let h = prop_height(k);
            assert!(h > 0.0 && h < 0.6, "{k:?}: {h}");
        }
        assert!(prop_height(PropKind::Ghost) > prop_height(PropKind::Scroll));
    }

    #[test]
    fn prop_sizes_and_model_names() {
        for k in ALL {
            let (w, h, d) = prop_size(k);
            assert!(w > 0.05 && w < 1.0 && d > 0.05 && d < 1.0 && h > 0.0 && h < 0.7, "{k:?}: {w} {h} {d}");
            assert!(crate::set::is_valid_name(k.model_name()));
            assert!((h - prop_height(k)).abs() < 0.15, "{k:?}");
        }
        assert_eq!(PropKind::AlarmClock.model_name(), "prop_alarm_clock");
    }

    #[test]
    fn pile_layout_gives_one_spot_per_item() {
        let l = pile_layout(7);
        assert_eq!(l.len(), 7);
        // нет двух предметов в одной точке
        for i in 0..l.len() {
            for j in i + 1..l.len() {
                assert_ne!(l[i].0, l[j].0);
            }
        }
        assert_eq!(pile_layout(12).len(), 12);
    }
}
