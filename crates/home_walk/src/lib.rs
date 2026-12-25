//! Прогулка по домам на колёсах: физика, герой, дверь, места, где можно
//! сесть или лечь. Отдельный крейт без связи с проигрывателем роликов,
//! чтобы целиком забрать его в игру.
//!
//! Физика — `avian3d` (движок, сделанный для Bevy), ходьба — `bevy-tnua`.

pub mod data;
pub mod figure;
pub mod home;
pub mod hud;
pub mod physics;
pub mod player;
pub mod shots;
pub mod sky;
pub mod walk;

pub use home::{CampSource, HomePlugin};
pub use physics::{HomePhysicsPlugin, Layer};
pub use player::{Led, spawn_player, spawn_walker, Player, PlayerInput, PlayerPlugin, Walker};
pub use walk::WalkPlugin;
