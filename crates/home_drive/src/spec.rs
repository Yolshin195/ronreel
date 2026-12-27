//! Настройки машины из файла: масса, подвеска, мотор, руль.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wheel {
    /// Имя узла в модели (`wheel_fl`), его крутит и поворачивает плагин.
    pub name: String,
    /// Центр колеса в покое, в осях машины.
    pub at: Vec3,
    pub radius: f32,
    #[serde(default)]
    pub steer: bool,
    #[serde(default)]
    pub drive: bool,
    #[serde(default)]
    pub hand: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Suspension {
    pub travel: f32,
    pub frequency: f32,
    pub damping: f32,
    pub anti_roll: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Engine {
    pub force: f32,
    /// м/с
    pub max_speed: f32,
    pub reverse_speed: f32,
    /// Как быстро мотор слушается педали, 1/с.
    pub response: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Brakes {
    pub force: f32,
    pub hand_force: f32,
    pub response: f32,
    /// Сопротивление качению и мотора без газа, Н.
    pub coast: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Steering {
    pub max_angle: f32,
    pub speed: f32,
    pub max_side_accel: f32,
    pub wheel_turns: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tyres {
    pub grip: f32,
    pub side_height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cameras {
    /// Сзади: расстояние и высота.
    pub chase: (f32, f32),
    /// Глаза водителя.
    pub cab: Vec3,
}

/// Файл машины (`vehicles/<имя>.ron`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename = "Vehicle")]
pub struct VehicleSpec {
    pub mass: f32,
    pub center_of_mass: Vec3,
    /// Коробки кузова: центр и полный размер.
    pub body: Vec<(Vec3, Vec3)>,
    pub wheels: Vec<Wheel>,
    pub suspension: Suspension,
    pub engine: Engine,
    pub brakes: Brakes,
    pub steering: Steering,
    pub tyres: Tyres,
    #[serde(default)]
    pub seats: BTreeMap<String, Vec3>,
    pub exit: Vec3,
    pub cameras: Cameras,
}

impl VehicleSpec {
    pub fn parse(text: &str) -> Result<Self, String> {
        let s: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        s.check()?;
        Ok(s)
    }

    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let p = path.as_ref();
        Self::parse(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?).map_err(|e| format!("{}: {e}", p.display()))
    }

    fn check(&self) -> Result<(), String> {
        if self.wheels.len() < 3 {
            return Err("нужно хотя бы три колеса".into());
        }
        if !self.wheels.iter().any(|w| w.drive) || !self.wheels.iter().any(|w| w.steer) {
            return Err("нужны ведущие (drive) и поворотные (steer) колёса".into());
        }
        if self.mass <= 0.0 || self.suspension.frequency <= 0.0 || self.suspension.travel <= 0.0 {
            return Err("масса, frequency и travel должны быть больше нуля".into());
        }
        Ok(())
    }

    /// Где передняя, поворотная ось.
    pub fn steer_axle(&self) -> f32 {
        let (n, x) = self.wheels.iter().filter(|w| w.steer).fold((0, 0.0), |(n, x), w| (n + 1, x + w.at.x));
        x / n.max(1) as f32
    }

    /// Нос и корма кузова вдоль X.
    pub fn ends(&self) -> (f32, f32) {
        self.body.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (c, s)| (lo.min(c.x - s.x * 0.5), hi.max(c.x + s.x * 0.5)))
    }

    /// Расстояние между осями.
    pub fn wheelbase(&self) -> f32 {
        let x = self.wheels.iter().map(|w| w.at.x);
        x.clone().fold(f32::MIN, f32::max) - x.fold(f32::MAX, f32::min)
    }
}
