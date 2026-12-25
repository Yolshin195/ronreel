//! Физика: плагин, слои столкновений и готовые наборы компонентов.
//!
//! Правило простое: всё, что стоит, — [`ground`] или [`house_body`] со
//! списком коробок, всё, что можно уронить и толкнуть, — [`loose`],
//! дверь — [`spawn_door`] (настоящая петля с пружиной).

use avian3d::prelude::*;
use bevy::prelude::*;

/// Слои столкновений. Кто с кем сталкивается, решает [`Layer::group`].
#[derive(PhysicsLayer, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    /// Земля, постройки, камни: всё неподвижное.
    #[default]
    World,
    /// Кузов дома и мебель в нём. Дом может ехать (`RigidBody::Kinematic`).
    House,
    /// Двери на петлях: не цепляются за свой косяк.
    Door,
    /// Вещи, которые падают и которые можно толкать.
    Loose,
    /// Герой.
    Player,
    /// Зоны без столкновений: «здесь можно сесть».
    Zone,
}

impl Layer {
    pub fn group(self) -> CollisionLayers {
        use Layer::*;
        match self {
            World => CollisionLayers::new(World, [House, Loose, Player, Door]),
            House => CollisionLayers::new(House, [World, Loose, Player]),
            Door => CollisionLayers::new(Door, [World, Loose, Player]),
            Loose => CollisionLayers::new(Loose, [World, House, Door, Loose, Player]),
            Player => CollisionLayers::new(Player, [World, House, Door, Loose]),
            Zone => CollisionLayers::new(Zone, LayerMask::NONE),
        }
    }
}

/// Движок физики с настройками под игру: метры, секунды, g = 9.81.
pub struct HomePhysicsPlugin;

impl Plugin for HomePhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .insert_resource(Gravity(Vec3::NEG_Y * 9.81));
    }
}

/// Неподвижная земля или постройка.
pub fn ground(collider: Collider) -> impl Bundle {
    (RigidBody::Static, collider, Layer::World.group(), Friction::new(0.9))
}

/// Тело дома. Стоит — `Static`, едет — `Kinematic` и `LinearVelocity`.
/// Коробки стен и мебели добавляются детьми через [`house_part`].
pub fn house_body(moving: bool) -> impl Bundle {
    (if moving { RigidBody::Kinematic } else { RigidBody::Static }, Visibility::default())
}

/// Коробка стены или мебели внутри дома, `size` — полный размер.
pub fn house_part(size: Vec3) -> impl Bundle {
    (Collider::cuboid(size.x, size.y, size.z), Layer::House.group(), Friction::new(0.8))
}

/// Вещь, которая падает и катится. Центр коллайдера — начало координат.
pub fn loose(collider: Collider, mass: f32) -> impl Bundle {
    (
        RigidBody::Dynamic,
        collider,
        Mass(mass),
        Layer::Loose.group(),
        Friction::new(0.7),
        Restitution::new(0.15),
        AngularDamping(0.6),
        LinearDamping(0.1),
    )
}

/// Дверь на петле с пружиной-доводчиком.
#[derive(Component, Debug, Clone)]
pub struct Door {
    /// Угол открытой двери, радианы (знак — в какую сторону).
    pub open_angle: f32,
    pub open: bool,
    pub joint: Entity,
}

/// Повесить дверь на дом. `hinge` — точка петли в координатах дома,
/// `leaf` — центр полотна относительно петли, `size` — размер полотна.
pub fn spawn_door(
    commands: &mut Commands,
    house: Entity,
    house_tf: Transform,
    hinge: Vec3,
    leaf: Vec3,
    size: Vec3,
    open_angle: f32,
) -> Entity {
    let (lo, hi) = if open_angle < 0.0 { (open_angle - 0.1, 0.0) } else { (0.0, open_angle + 0.1) };
    let door = commands
        .spawn((
            Name::new("door"),
            RigidBody::Dynamic,
            Transform::from_translation(house_tf.transform_point(hinge)).with_rotation(house_tf.rotation),
            Visibility::default(),
            Mass(22.0),
            AngularDamping(1.5),
            SleepingDisabled,
            children![(
                Transform::from_translation(leaf),
                Collider::cuboid(size.x, size.y, size.z),
                Layer::Door.group(),
            )],
        ))
        .id();
    let joint = commands
        .spawn(
            RevoluteJoint::new(house, door)
                .with_hinge_axis(Vec3::Y)
                .with_local_anchor1(hinge)
                .with_local_anchor2(Vec3::ZERO)
                .with_angle_limits(lo, hi)
                .with_motor(
                    AngularMotor::new(MotorModel::SpringDamper { frequency: 0.9, damping_ratio: 1.0 })
                        .with_max_torque(140.0),
                ),
        )
        .id();
    commands.entity(door).insert(Door { open_angle, open: false, joint });
    door
}

/// Довести дверь туда, куда велит `Door::open`. Открытая дверь пропускает
/// героя: иначе полотно упирается в того, кто стоит на пороге, и не пускает.
pub fn drive_doors(
    doors: Query<(&Door, &Children), Changed<Door>>,
    mut joints: Query<&mut RevoluteJoint>,
    leaves: Query<(), With<CollisionLayers>>,
    mut commands: Commands,
) {
    for (d, leaf) in &doors {
        for c in leaf.iter() {
            if leaves.contains(c) {
                let mut l = Layer::Door.group();
                if d.open {
                    l.filters.remove(Layer::Player);
                }
                commands.entity(c).insert(l);
            }
        }
        if let Ok(mut j) = joints.get_mut(d.joint) {
            j.motor.target_position = if d.open { d.open_angle } else { 0.0 };
        }
    }
}
