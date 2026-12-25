//! Герой: капсула, которая «плывёт» над полом на пружине (`bevy-tnua`),
//! поэтому сама поднимается по ступеням и ни за что не цепляется.
//! Управление приходит через [`PlayerInput`], откуда угодно: клавиши,
//! палец на экране, сеть.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_tnua::builtins::{TnuaBuiltinJump, TnuaBuiltinJumpConfig, TnuaBuiltinWalk, TnuaBuiltinWalkConfig};
use bevy_tnua::prelude::*;
use bevy_tnua_avian3d::prelude::*;

use crate::data::SeatDef;
use crate::physics::{drive_doors, Layer};

/// Рост 1,7 м. Центр капсулы на этой высоте над полом.
pub const FLOAT: f32 = 1.02;
/// Полувысота капсулы: снизу остаётся 0,38 м, это запас на ступеньку.
pub const HALF: f32 = 0.64;
pub const RADIUS: f32 = 0.25;
/// Глаза относительно центра капсулы.
pub const EYE: f32 = 0.55;

#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
pub enum Moves {
    Jump(TnuaBuiltinJump),
}

/// Персонаж. Тип один на всех: и у человека за клавишами, и у Claude через
/// MCP. Здесь только то, чего он сейчас хочет от своего тела, а кто это
/// решает — отдельно: [`Player`] ведут клавиши, другого ведёт кто угодно.
#[derive(Component, Default, Debug, Clone)]
pub struct Walker {
    /// Вправо и вперёд, от -1 до 1.
    pub walk: Vec2,
    pub run: bool,
    pub jump: bool,
    /// Куда смотрит, радианы. 0 — на −Z.
    pub yaw: f32,
    pub pitch: f32,
    /// Где сидит: место и дом (или лагерь), к которому оно привязано.
    pub seat: Option<(SeatDef, Entity)>,
}

impl Walker {
    pub fn sits_on(&self, key: &str, owner: Entity) -> bool {
        self.seat.as_ref().is_some_and(|(s, e)| s.key == key && *e == owner)
    }
}

/// Персонаж, которого ведёт человек у этого окна.
#[derive(Component)]
pub struct Player;

/// Персонажем человека сейчас управляет сценарий: клавиши ждут.
#[derive(Component, Default)]
pub struct Led;

/// Чего хочет игрок в этом кадре.
#[derive(Resource, Default, Debug)]
pub struct PlayerInput {
    /// Вправо и вперёд, от -1 до 1.
    pub walk: Vec2,
    pub run: bool,
    pub jump: bool,
    /// Куда смотрит, радианы. 0 — на −Z.
    pub yaw: f32,
    pub pitch: f32,
    /// Сидит или лежит: ноги не работают.
    pub seated: bool,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerInput>()
            .add_plugins((TnuaControllerPlugin::<Moves>::new(FixedUpdate), TnuaAvian3dPlugin::new(FixedUpdate)))
            .add_systems(FixedUpdate, (obey_keys, feed).chain().in_set(TnuaUserControlsSystems))
            .add_systems(Update, drive_doors);
    }
}

/// Поставить героя ногами в точку `feet`.
pub fn spawn_player(commands: &mut Commands, configs: &mut Assets<MovesConfig>, feet: Vec3) -> Entity {
    let e = spawn_walker(commands, configs, "player", feet);
    commands.entity(e).insert(Player);
    e
}

/// Поставить персонажа: тело, ноги и физика у всех одинаковые.
pub fn spawn_walker(commands: &mut Commands, configs: &mut Assets<MovesConfig>, name: &str, feet: Vec3) -> Entity {
    let config = configs.add(MovesConfig {
        basis: TnuaBuiltinWalkConfig {
            speed: 2.6,
            float_height: FLOAT,
            cling_distance: 0.35,
            spring_strength: 380.0,
            spring_dampening: 1.1,
            acceleration: 28.0,
            air_acceleration: 9.0,
            max_slope: 0.85,
            ..default()
        },
        jump: TnuaBuiltinJumpConfig { height: 0.75, ..default() },
    });
    commands
        .spawn((
            Name::new(name.to_string()),
            Walker::default(),
            Transform::from_translation(feet + Vec3::Y * FLOAT),
            RigidBody::Dynamic,
            Collider::capsule(RADIUS, 2.0 * (HALF - RADIUS)),
            Mass(70.0),
            Friction::new(0.0),
            LockedAxes::ROTATION_LOCKED,
            Layer::Player.group(),
            SleepingDisabled,
            TnuaController::<Moves>::default(),
            TnuaConfig::<Moves>(config),
            TnuaAvian3dSensorShape(Collider::cylinder(RADIUS * 0.8, 0.0)),
        ))
        .id()
}

/// Клавиши человека — такие же желания персонажа, как и любые другие.
fn obey_keys(input: Res<PlayerInput>, mut q: Query<&mut Walker, (With<Player>, Without<Led>)>) {
    for mut w in &mut q {
        w.walk = if input.seated { Vec2::ZERO } else { input.walk };
        w.run = input.run;
        w.jump = input.jump && !input.seated;
        w.yaw = input.yaw;
        w.pitch = input.pitch;
    }
}

fn feed(mut q: Query<(&Walker, &mut TnuaController<Moves>)>) {
    for (me, mut c) in &mut q {
        c.initiate_action_feeding();
        let w = if me.seat.is_some() { Vec2::ZERO } else { me.walk.clamp_length_max(1.0) };
        let dir = Quat::from_rotation_y(me.yaw) * Vec3::new(w.x, 0.0, -w.y);
        c.basis = TnuaBuiltinWalk { desired_motion: dir * if me.run { 1.8 } else { 1.0 }, desired_forward: None };
        if me.jump && me.seat.is_none() {
            c.action(Moves::Jump(default()));
        }
    }
}
