//! Файлы RON: дом (`homes/<имя>.ron`), предметы (`homes/items.ron`) и
//! лагерь (`homes/camp.ron`). Чистые данные, без Bevy.

use serde::Deserialize;
use std::collections::HashMap;

pub type V3 = (f32, f32, f32);

/// Дом: кузов, что где стоит, где можно сесть и лечь.
#[derive(Deserialize, Clone, Debug)]
pub struct HomeDef {
    pub name: String,
    pub title: String,
    /// Модель кузова: `homes/shells/<shell>.glb`.
    pub shell: String,
    /// Есть ли `homes/driving/<shell>.ron`: числа для езды.
    #[serde(default = "yes")]
    pub drives: bool,
    #[serde(default)]
    pub doors: Vec<DoorDef>,
    #[serde(default)]
    pub toggles: Vec<ToggleDef>,
    #[serde(default)]
    pub seats: Vec<SeatDef>,
    #[serde(default)]
    pub lights: Vec<LightDef>,
    #[serde(default)]
    pub items: Vec<ItemAt>,
    /// Модели прямо в координатах дома, без своих столкновений
    /// (`homes/<путь>.glb`): например, пробная обстановка одним куском.
    #[serde(default)]
    pub fittings: Vec<String>,
    /// Коробки стен: центр и полный размер.
    #[serde(default)]
    pub colliders: Vec<(V3, V3)>,
    /// Просторный дом: коробки комнат, внутри которых смотрим глазами героя.
    /// Пусто — тесный дом на колёсах, салон считается по стенам.
    #[serde(default)]
    pub room: Vec<(V3, V3)>,
}

fn yes() -> bool {
    true
}

/// Дверь на петле. Полотно — узел кузова `node` или отдельная модель `model`.
#[derive(Deserialize, Clone, Debug)]
pub struct DoorDef {
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub model: String,
    pub label: String,
    pub hinge: V3,
    pub leaf: V3,
    pub size: V3,
    /// Угол открытой двери, радианы.
    pub angle: f32,
}

/// Деталь с двумя состояниями (тент сложен и выдвинут).
#[derive(Deserialize, Clone, Debug)]
pub struct ToggleDef {
    pub closed: String,
    pub open: String,
    pub label_open: String,
    pub label_close: String,
    pub at: V3,
    pub start_open: bool,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatKind {
    Sit,
    Lie,
    /// За рулём: влево и вправо крутят руль.
    Drive,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SeatDef {
    pub key: String,
    pub label: String,
    pub kind: SeatKind,
    /// К этой точке подходят.
    pub at: V3,
    /// Глаза, поворот и наклон головы в градусах.
    pub eye: V3,
    pub yaw: f32,
    pub pitch: f32,
    /// Куда поставить ноги, когда встал.
    pub exit: V3,
    pub reach: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LightDef {
    pub at: V3,
    pub color: V3,
    /// Световой поток, люмены.
    pub power: f32,
    pub range: f32,
    #[serde(default)]
    pub shadow: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ItemAt {
    pub model: String,
    pub at: V3,
    #[serde(default)]
    pub yaw: f32,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    Ball,
    Cyl,
}

/// Предмет библиотеки: чем он сталкивается и чем светит.
#[derive(Deserialize, Clone, Debug)]
pub struct ItemDef {
    pub cols: Vec<(V3, V3)>,
    /// Падает и толкается: фигура и масса в кг.
    pub loose: Option<(Shape, f32)>,
    pub lights: Vec<LightDef>,
    #[serde(default)]
    pub rug: bool,
}

pub type ItemLib = HashMap<String, ItemDef>;

#[derive(Deserialize, Clone, Debug)]
pub struct CampDef {
    /// Модель поляны: `homes/<ground>.glb`. Пусто — землю даёт кто-то другой
    /// (большая карта).
    #[serde(default)]
    pub ground: String,
    /// Неровная земля: имя узла в модели поляны (`"узел.материал"`), по
    /// которому ходят. Пусто — ровная плоскость на высоте 0.
    #[serde(default)]
    pub terrain: String,
    pub homes: Vec<HomeAt>,
    pub items: Vec<ItemAt>,
    pub colliders: Vec<(V3, V3)>,
    pub lights: Vec<LightDef>,
    #[serde(default)]
    pub seats: Vec<SeatDef>,
    /// Где появляется герой и куда смотрит (градусы).
    pub spawn: V3,
    pub spawn_yaw: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct HomeAt {
    pub home: String,
    pub at: V3,
    pub yaw: f32,
}

pub fn parse<T: serde::de::DeserializeOwned>(what: &str, text: &str) -> Result<T, String> {
    ron::from_str(text).map_err(|e| format!("{what}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/homes")
    }

    /// Всё, на что ссылаются файлы, лежит рядом.
    #[test]
    fn files_are_consistent() {
        let read = |p: &str| std::fs::read_to_string(dir().join(p)).unwrap();
        let lib: ItemLib = parse("items", &read("items.ron")).unwrap();
        let camp: CampDef = parse("camp", &read("camp.ron")).unwrap();
        assert!(dir().join(format!("{}.glb", camp.ground)).exists());
        let mut items = camp.items.clone();
        for h in &camp.homes {
            let home: HomeDef = parse(&h.home, &read(&format!("{}.ron", h.home))).unwrap();
            assert!(dir().join(format!("shells/{}.glb", home.shell)).exists(), "{}", home.shell);
            assert!(home.seats.iter().any(|s| s.kind == SeatKind::Drive), "{}: нет руля", home.name);
            assert!(home.seats.iter().any(|s| s.kind == SeatKind::Lie), "{}: нет кровати", home.name);
            items.extend(home.items);
        }
        for i in items {
            assert!(lib.contains_key(&i.model), "нет в items.ron: {}", i.model);
            assert!(dir().join(format!("items/{}.glb", i.model)).exists(), "нет модели: {}", i.model);
        }
    }
}
