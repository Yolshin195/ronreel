//! Ядро конвейера: формат сценария (RON) и timeline.
//!
//! Здесь нет Bevy, поэтому всё тестируется без видеокарты:
//! `cargo test -p scene_core`.

pub mod camcorder;
pub mod director;
pub mod look;
pub mod nav;
pub mod props;
pub mod rig;
pub mod scenario;
pub mod set;
pub mod timeline;

pub use camcorder::{CamMode, CamOp, ShotSize};
pub use scenario::{Action, Cover, Format, Scenario, Step, ValidationError, RESERVED_ACTORS};
pub use props::{PileItem, PropKind};
pub use rig::{GestureKind, HumanoidLook, Joint, Mood, Pose, Rig};
pub use set::{ActorDef, ByFormat, CameraDef, Light, Object, SceneDef, Shape, V3};
pub use look::{Look, Paint};
pub use timeline::{ease_in_out, ease_in_out_back, ease_out_back, lerp, smoother, Timeline};
