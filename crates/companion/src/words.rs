//! Мир словами: кто и что рядом, где это от Claude и как оно называется.
//! Отсюда же имена, которые понимают просьбы.

use avian3d::prelude::LinearVelocity;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use dusk_walk::view::in_home;
use dusk_walk::Walk;
use dusk_world::Piece;
use home_walk::data::{SeatDef, SeatKind};
use home_walk::home::{Home, LooseItem, Spot, Toggle};
use home_walk::physics::Door;
use home_walk::player::{EYE, FLOAT};
use home_walk::{Player, Walker};
use serde_json::{json, Value};

use crate::mind::Mind;
use crate::Resident;

/// Кто сейчас на карте: один список на всех, кем бы кто ни управлялся.
#[derive(Resource, Default)]
pub struct Roster(pub Vec<Person>);

#[derive(Clone, Debug)]
pub struct Person {
    pub entity: Entity,
    pub name: String,
    pub title: String,
    pub human: bool,
    /// Середина тела.
    pub at: Vec3,
    pub speed: f32,
    pub yaw: f32,
    pub seat: Option<(SeatDef, Entity)>,
}

impl Person {
    fn sits_on(&self, key: &str, owner: Entity) -> bool {
        self.seat.as_ref().is_some_and(|(s, e)| s.key == key && *e == owner)
    }
}

pub fn count_people(mut roster: ResMut<Roster>, q: Query<(Entity, &Transform, &Walker, &LinearVelocity, Has<Player>, Option<&Resident>)>) {
    roster.0 = q
        .iter()
        .map(|(entity, t, w, v, human, r)| Person {
            entity,
            name: r.map(|r| r.name).unwrap_or("player").into(),
            title: r.map(|r| r.title).unwrap_or("человек").into(),
            human,
            at: t.translation,
            speed: Vec2::new(v.x, v.z).length(),
            yaw: w.yaw,
            seat: w.seat.clone(),
        })
        .collect();
}

/// Всё, что персонаж может узнать о мире. Только чтение.
#[derive(SystemParam)]
pub struct Scene<'w, 's> {
    all: Query<'w, 's, &'static GlobalTransform>,
    roster: Res<'w, Roster>,
    homes: Query<'w, 's, (Entity, &'static Home, &'static GlobalTransform)>,
    spots: Query<'w, 's, (Entity, &'static Spot, &'static ChildOf)>,
    doors: Query<'w, 's, (&'static Door, &'static Name)>,
    toggles: Query<'w, 's, &'static Toggle>,
    loose: Query<'w, 's, (Entity, &'static Name), With<LooseItem>>,
    pieces: Query<'w, 's, (Entity, &'static Piece, Option<&'static bevy::camera::visibility::VisibilityRange>)>,
    bodies: Query<'w, 's, &'static avian3d::prelude::RigidBody>,
    fires: Query<'w, 's, (Entity, &'static Name), Without<Piece>>,
    walk: Option<Res<'w, Walk>>,
    ways: Option<Res<'w, crate::survey::Ways>>,
}

/// То, к чему можно подойти.
#[derive(Debug, Clone)]
pub struct Found {
    /// `PLACEHOLDER` — просто точка карты.
    pub entity: Entity,
    pub at: Vec3,
    pub name: String,
    /// На каком расстоянии остановиться.
    pub near: f32,
    pub person: bool,
}

/// Как называются предметы карты: ключ для просьб и слово.
fn noun(piece: &str) -> Option<(&'static str, &'static str)> {
    let known = [
        ("bench", "скамейка"), ("sign", "указатель"), ("fountain", "фонтан"), ("lamp_post", "фонарь"), ("stall", "прилавок"),
        ("cafe", "кафе"), ("inn", "гостиница"), ("tower", "башня"), ("canopy", "навес заправки"), ("station_shop", "магазин заправки"),
        ("mill", "мельница"), ("hut", "избушка"), ("dock", "причал"), ("picnic", "стол для пикника"), ("camp_gate", "ворота стоянки"),
        ("water_tower", "водонапорная башня"), ("hay", "стог сена"), ("crate", "ящик"), ("barrel", "бочка"), ("rock", "камень"), ("price_sign", "табло с ценами"),
        ("tyres", "покрышки"),
    ];
    if let Some(k) = known.iter().find(|k| k.0 == piece) {
        return Some(*k);
    }
    match piece {
        p if p.starts_with("van_") => Some(("van", "дом на колёсах")),
        p if p.starts_with("cot_") || p.starts_with("two_") || p.starts_with("row_") => Some(("house", "дом")),
        _ => None,
    }
}

fn thing(name: &str) -> &str {
    match name {
        "crate" => "ящик",
        "barrel" => "бочка",
        "ball_play" => "мяч",
        "book_blue" | "book_red" => "книга",
        "mug_tin" => "кружка",
        "mango" => "манго",
        "dice_big" => "игральный кубик",
        n => n,
    }
}

/// Направление от взгляда персонажа, словами.
pub fn side(yaw: f32, d: Vec3) -> &'static str {
    let a = ((-d.x).atan2(-d.z) - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    match (a.to_degrees() / 45.0).round() as i32 {
        0 => "впереди",
        1 => "впереди слева",
        2 => "слева",
        3 => "сзади слева",
        -1 => "впереди справа",
        -2 => "справа",
        -3 => "сзади справа",
        _ => "сзади",
    }
}

pub fn round(x: f32) -> f64 {
    (x as f64 * 10.0).round() / 10.0
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase().replace('ё', "е") == b.trim().to_lowercase().replace('ё', "е")
}

fn holds(text: &str, part: &str) -> bool {
    text.to_lowercase().replace('ё', "е").contains(&part.trim().to_lowercase().replace('ё', "е"))
}

impl Scene<'_, '_> {
    pub fn human(&self) -> Option<Entity> {
        self.roster.0.iter().find(|p| p.human).map(|p| p.entity)
    }

    pub fn person(&self, e: Entity) -> Option<&Person> {
        self.roster.0.iter().find(|p| p.entity == e)
    }

    pub fn people(&self) -> &[Person] {
        &self.roster.0
    }

    pub fn is_person(&self, e: Entity) -> bool {
        self.person(e).is_some()
    }

    pub fn at(&self, e: Entity) -> Option<Vec3> {
        self.person(e).map(|p| p.at).or_else(|| self.all.get(e).ok().map(|t| t.translation()))
    }

    /// Точка дома (или мира) в координатах мира.
    pub fn world(&self, home: Option<Entity>, p: Vec3) -> Vec3 {
        home.and_then(|h| self.all.get(h).ok()).map(|t| t.transform_point(p)).unwrap_or(p)
    }

    /// Дом сейчас машина: внутри не ходят, пол и стены отдыхают.
    pub fn rolling(&self, home: Entity) -> bool {
        self.bodies.get(home).is_ok_and(|b| *b != avian3d::prelude::RigidBody::Static)
    }

    /// Точка у двери снаружи.
    pub fn doorstep(&self, home: Entity) -> Option<Vec3> {
        let (_, h, t) = self.homes.get(home).ok()?;
        let d = h.0.doors.first()?;
        let c = home_walk::home::v(d.hinge) + home_walk::home::v(d.leaf);
        Some(t.transform_point(Vec3::new(c.x, 0.0, c.z + c.z.signum() * 1.0)))
    }

    pub fn turn_of(&self, home: Entity) -> f32 {
        self.all.get(home).map(|t| t.rotation().to_euler(EulerRot::YXZ).0).unwrap_or(0.0)
    }

    /// Куда смотреть, чтобы встретиться взглядом (или просто на вещь).
    pub fn eyes(&self, e: Entity) -> Option<Vec3> {
        self.at(e).map(|p| if self.is_person(e) { p + Vec3::Y * EYE } else { p })
    }

    /// Дом, внутри которого эта точка (на высоте глаз).
    pub fn home_at(&self, eye: Vec3) -> Option<(Entity, &Home, &GlobalTransform)> {
        self.homes.iter().find(|(_, h, t)| in_home(h, t, eye))
    }

    /// Открыть входную дверь дома, если она закрыта.
    pub fn open_door(&self, home: Entity, commands: &mut Commands) {
        let Ok((_, h, _)) = self.homes.get(home) else { return };
        let Some(first) = h.0.doors.first() else { return };
        for (_, s, p) in &self.spots {
            if let Spot::Door(d) = s
                && p.parent() == home
                && let Ok((door, name)) = self.doors.get(*d)
                && !door.open
                && name.as_str().ends_with(&first.label)
            {
                self.flip(s, commands);
            }
        }
    }

    /// Открыть или закрыть.
    pub fn flip(&self, spot: &Spot, commands: &mut Commands) {
        match spot {
            Spot::Door(d) => {
                commands.entity(*d).entry::<Door>().and_modify(|mut d| d.open = !d.open);
            }
            Spot::Toggle(t) => {
                commands.entity(*t).entry::<Toggle>().and_modify(|mut t| t.open = !t.open);
            }
            Spot::Seat(_) | Spot::Button(_) => {}
        }
    }

    pub fn spot(&self, e: Entity) -> Option<(&Spot, Entity)> {
        self.spots.get(e).ok().map(|(_, s, p)| (s, p.parent()))
    }

    fn seat_id(&self, s: &SeatDef, owner: Entity) -> String {
        match self.homes.get(owner) {
            Ok((_, h, _)) => format!("{}.{}", h.0.name, s.key),
            Err(_) => s.key.clone(),
        }
    }

    pub fn taken(&self, spot: Entity) -> bool {
        match self.spot(spot) {
            Some((Spot::Seat(s), owner)) => self.roster.0.iter().any(|p| p.sits_on(&s.key, owner)),
            _ => false,
        }
    }

    /// Свободное место в доме, где едут, а не ведут.
    pub fn passenger(&self, home: Entity, from: Vec3) -> Option<Entity> {
        let (_, h, _) = self.homes.get(home).ok()?;
        let floor = h.0.doors.first().map(|d| d.hinge.1)?;
        self.spots
            .iter()
            .filter(|(e, s, p)| {
                p.parent() == home && matches!(s, Spot::Seat(s) if s.kind == SeatKind::Sit && (s.at.1 - floor).abs() < 0.2) && !self.taken(*e)
            })
            // место пассажира в кабине лучше дивана
            .min_by(|a, b| {
                let k = |x: &(Entity, &Spot, &ChildOf)| {
                    let cab = matches!(x.1, Spot::Seat(s) if s.key.contains("passenger") || s.key.contains("mate"));
                    self.at(x.0).map(|p| p.distance(from)).unwrap_or(f32::MAX) - if cab { 100.0 } else { 0.0 }
                };
                k(a).total_cmp(&k(b))
            })
            .map(|s| s.0)
    }

    /// Место по имени: `log`, `bus_glade.sofa`, `sofa` или слово из названия.
    pub fn seat(&self, want: &str, here: Vec3) -> Result<(Entity, String), String> {
        let mut list: Vec<(u8, f32, Entity, String)> = vec![];
        for (e, s, p) in &self.spots {
            let Spot::Seat(s) = s else { continue };
            let id = self.seat_id(s, p.parent());
            let rank = if same(&id, want) {
                0
            } else if same(&s.key, want) {
                1
            } else if holds(&s.label, want) || holds(&id, want) || (holds(want, "костр") && s.key.starts_with("log")) || (holds("fire campfire", want) && s.key.starts_with("log")) {
                2
            } else {
                continue;
            };
            let d = self.at(e).map(|p| p.distance(here)).unwrap_or(f32::MAX);
            list.push((rank + if self.taken(e) { 10 } else { 0 }, d, e, format!("{} ({id})", s.label.to_lowercase())));
        }
        list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        match list.into_iter().next() {
            Some((r, _, _, name)) if r >= 10 => Err(format!("занято: {name}")),
            Some((_, _, e, name)) => Ok((e, name)),
            None => Err(format!("нет места «{want}»; какие есть рядом, скажет look_around (seats)")),
        }
    }

    /// Дверь или тент рядом.
    pub fn usable(&self, want: &str, here: Vec3) -> Result<(Entity, String), String> {
        self.spots
            .iter()
            .filter_map(|(e, s, _)| {
                let label = self.label(s)?;
                let d = self.at(e)?.distance(here);
                let english = matches!(s, Spot::Door(_)) && holds("door", want) || matches!(s, Spot::Toggle(_)) && holds("awning", want);
                (d < 40.0 && (want.trim().is_empty() || holds(&label, want) || english)).then_some((d, e, label))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e, l)| (e, l))
            .ok_or(format!("рядом нет «{want}»: можно door (дверь) или awning (тент)"))
    }

    fn label(&self, s: &Spot) -> Option<String> {
        match s {
            Spot::Door(d) => self.doors.get(*d).ok().map(|(d, n)| {
                let what = n.as_str().trim_start_matches("door:");
                format!("{}: {what}", if d.open { "закрыть дверь" } else { "открыть дверь" })
            }),
            Spot::Toggle(t) => self.toggles.get(*t).ok().map(|t| if t.open { t.def.label_close.to_lowercase() } else { t.def.label_open.to_lowercase() }),
            Spot::Seat(_) | Spot::Button(_) => None,
        }
    }

    /// Место карты по ключу или названию.
    pub fn place(&self, want: &str) -> Result<(String, Vec3, f32), String> {
        let list = self.walk.as_ref().map(|w| w.0.starts.as_slice()).unwrap_or_default();
        list.iter()
            .find(|s| same(&s.0, want) || same(&s.1, want))
            .or_else(|| list.iter().find(|s| holds(&s.1, want)))
            .map(|s| (s.1.clone(), s.2, s.3.to_radians()))
            .ok_or_else(|| format!("нет места «{want}», есть: {}", list.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ")))
    }

    /// Земля в точке карты.
    pub fn ground(&self, x: f32, z: f32) -> Option<Vec3> {
        let w = &self.ways.as_ref()?.0;
        let y = w.height[w.index(Vec3::new(x, 0.0, z))?];
        (y > -1e6).then_some(Vec3::new(x, y, z))
    }

    /// Человек, место, сиденье или предмет по имени: ближайший подходящий.
    pub fn find(&self, want: &str, here: Vec3) -> Result<Found, String> {
        if ["player", "human", "human player", "hero", "человек", "игрок", "ты"].iter().any(|n| same(n, want)) {
            let e = self.human().ok_or("человека на карте нет")?;
            let at = self.at(e).unwrap_or_default() - Vec3::Y * FLOAT;
            return Ok(Found { entity: e, at, name: "человек".into(), near: 1.5, person: true });
        }
        if let Some(p) = self.roster.0.iter().find(|p| same(&p.name, want) || same(&p.title, want)) {
            return Ok(Found { entity: p.entity, at: p.at - Vec3::Y * FLOAT, name: p.title.to_lowercase(), near: 1.5, person: true });
        }
        if let Ok((name, at, _)) = self.place(want) {
            return Ok(Found { entity: Entity::PLACEHOLDER, at, name, near: 0.6, person: false });
        }
        if ["fire", "campfire", "костер"].iter().any(|n| same(n, want)) {
            let near = self.fires.iter().filter(|f| f.1.as_str() == "пламя").filter_map(|f| Some((f.0, self.at(f.0)?))).min_by(|a, b| a.1.distance(here).total_cmp(&b.1.distance(here)));
            let (e, at) = near.ok_or("костра рядом нет")?;
            return Ok(Found { entity: e, at, name: "костёр".into(), near: 1.6, person: false });
        }
        // автобусов на карте два: у костра и на стоянке, нужен ближний
        let named = |h: &Home| same(&h.0.name, want) || holds(&h.0.title, want) || holds("bus автобус", want) && h.0.name.starts_with("bus");
        let near = |t: &GlobalTransform| t.translation().distance(here);
        if let Some((_, h, t)) = self.homes.iter().filter(|h| named(h.1)).min_by(|a, b| near(a.2).total_cmp(&near(b.2))) {
            // к дому подходят со стороны двери
            let door = h.0.doors.first().map(|d| home_walk::home::v(d.hinge) + home_walk::home::v(d.leaf)).unwrap_or_default();
            let p = Vec3::new(door.x, 0.0, door.z + door.z.signum() * 1.3);
            return Ok(Found { entity: Entity::PLACEHOLDER, at: t.transform_point(p), name: h.0.title.clone(), near: 0.4, person: false });
        }
        if let Ok((e, name)) = self.seat(want, here) {
            return Ok(Found { entity: e, at: self.at(e).unwrap_or_default(), name, near: 0.7, person: false });
        }
        let mut best: Option<(f32, Found)> = None;
        let mut offer = |e: Entity, name: &str, near: f32| {
            if let Some(at) = self.at(e) {
                let d = at.distance(here);
                if best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, Found { entity: e, at, name: name.into(), near, person: false }));
                }
            }
        };
        for (e, n) in &self.loose {
            if same(n.as_str(), want) || holds(thing(n.as_str()), want) {
                offer(e, thing(n.as_str()), 0.9);
            }
        }
        for (e, p, r) in &self.pieces {
            if r.is_some_and(|r| r.start_margin.start > 0.0) {
                continue;
            }
            if let Some((key, word)) = noun(&p.0)
                && (same(key, want) || same(&p.0, want) || holds(word, want))
            {
                offer(e, word, 1.6);
            }
        }
        best.map(|b| b.1).ok_or(format!("не знаю, что такое «{want}»; имена даёт look_around"))
    }
}

fn posture(scene: &Scene, w: &Person) -> String {
    if let Some((s, home)) = &w.seat {
        return match s.kind {
            SeatKind::Drive => "за рулём".into(),
            SeatKind::Lie => format!("лежит ({})", scene.seat_id(s, *home)),
            SeatKind::Sit => format!("сидит ({})", scene.seat_id(s, *home)),
        };
    }
    match w.speed {
        s if s < 0.3 => "стоит".into(),
        s if s < 3.2 => "идёт".into(),
        _ => "бежит".into(),
    }
}

/// Рядом с чем он стоит — для ответа «застрял».
pub fn near_name(scene: &Scene, feet: Vec3) -> String {
    match scene.find_nearest_word(feet) {
        Some(n) => format!(" (рядом {n})"),
        None => String::new(),
    }
}

impl Scene<'_, '_> {
    fn find_nearest_word(&self, feet: Vec3) -> Option<String> {
        self.nearby(feet, 4.0).into_iter().next().map(|(_, _, w)| w)
    }

    /// Предметы вокруг: расстояние, где, слово.
    fn nearby(&self, here: Vec3, r: f32) -> Vec<(f32, Vec3, String)> {
        let mut out = vec![];
        for (e, p, range) in &self.pieces {
            if range.is_some_and(|r| r.start_margin.start > 0.0) {
                continue;
            }
            if let (Some((_, word)), Some(at)) = (noun(&p.0), self.at(e)) {
                out.push((at.distance(here), at, word.to_string()));
            }
        }
        for (e, n) in &self.loose {
            if let Some(at) = self.at(e) {
                out.push((at.distance(here), at, thing(n.as_str()).to_string()));
            }
        }
        for (e, n) in &self.fires {
            if n.as_str() == "пламя"
                && let Some(at) = self.at(e)
            {
                out.push((at.distance(here), at, "костёр".into()));
            }
        }
        out.retain(|x| x.0 < r);
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

/// Ответ `look_around`.
pub fn around(scene: &Scene, me: Entity, here: Vec3, w: &Walker, mind: &Mind) -> Value {
    let feet = here - Vec3::Y * FLOAT;
    let where_is = |p: Vec3| json!({"distance": round((p - feet).with_y(0.0).length()), "direction": side(w.yaw, p - feet)});
    let with = |mut a: Value, p: Vec3| {
        let b = where_is(p);
        a["distance"] = b["distance"].clone();
        a["direction"] = b["direction"].clone();
        a
    };
    let people: Vec<Value> = scene
        .people()
        .iter()
        .filter(|p| p.entity != me)
        .map(|p| {
            let at = p.at - Vec3::Y * FLOAT;
            let look = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
            let at_me = (feet - at).with_y(0.0).normalize_or_zero().dot(look) > 0.9;
            let mut j = with(json!({"name": p.name, "title": p.title, "human": p.human, "doing": posture(scene, p), "looks_at_you": at_me}), at);
            if let Some((_, h, _)) = scene.home_at(at + Vec3::Y * (EYE + FLOAT)) {
                j["inside"] = json!(h.0.title);
            }
            j
        })
        .collect();
    let mut seats: Vec<(f32, Value)> = scene
        .spots
        .iter()
        .filter_map(|(e, s, p)| {
            let Spot::Seat(s) = s else { return None };
            let at = scene.at(e)?;
            let mine = w.sits_on(&s.key, p.parent());
            Some((at.distance(feet), with(json!({"id": scene.seat_id(s, p.parent()), "label": s.label, "free": !scene.taken(e) && !mine}), at)))
        })
        .filter(|s| s.0 < 25.0)
        .collect();
    seats.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut usable: Vec<(f32, Value)> = scene
        .spots
        .iter()
        .filter_map(|(e, s, _)| {
            let at = scene.at(e)?;
            Some((at.distance(feet), with(json!({"can": scene.label(s)?}), at)))
        })
        .filter(|s| s.0 < 15.0)
        .collect();
    usable.sort_by(|a, b| a.0.total_cmp(&b.0));
    // одинаковые вещи рядом — одной строкой
    let mut things: Vec<(String, usize, Vec3)> = vec![];
    for (_, at, word) in scene.nearby(feet, 30.0) {
        match things.iter_mut().find(|t| t.0 == word) {
            Some(t) => t.1 += 1,
            None => things.push((word, 1, at)),
        }
    }
    let homes: Vec<Value> = scene.homes.iter().filter(|h| h.2.translation().distance(here) < 60.0).map(|(_, h, t)| with(json!({"id": h.0.name, "title": h.0.title}), t.translation())).collect();
    let places: Vec<Value> = scene.walk.iter().flat_map(|w| w.0.starts.iter()).map(|s| with(json!({"id": s.0, "title": s.1}), s.2)).collect();
    json!({
        "you": {"at": [round(feet.x), round(feet.y), round(feet.z)], "doing": mind.doing(w), "last_result": mind.result,
                "inside": scene.home_at(here + Vec3::Y * EYE).map(|h| h.1.0.title.clone())},
        "people": people,
        "homes": homes,
        "seats": seats.into_iter().map(|s| s.1).collect::<Vec<_>>(),
        "usable": usable.into_iter().map(|s| s.1).collect::<Vec<_>>(),
        "things_nearest_of_each_kind": things.into_iter().take(14).map(|(n, k, at)| with(json!({"name": n, "count": k}), at)).collect::<Vec<_>>(),
        "places": places,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_follow_the_look() {
        assert_eq!(side(0.0, Vec3::NEG_Z), "впереди");
        assert_eq!(side(0.0, Vec3::X), "справа");
        assert_eq!(side(0.0, Vec3::Z), "сзади");
        // повернулся налево: то, что было слева, теперь впереди
        assert_eq!(side(std::f32::consts::FRAC_PI_2, Vec3::NEG_X), "впереди");
    }

    #[test]
    fn names_are_matched_loosely() {
        assert!(same("Костёр", "костер") && holds("Сесть у костра", "костр"));
        assert_eq!(noun("van_2"), Some(("van", "дом на колёсах")));
        assert_eq!(noun("fir"), None);
    }
}
