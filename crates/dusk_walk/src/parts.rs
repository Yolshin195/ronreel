//! Детали из коробок и труб, слитые в одну сетку на материал.

use bevy::prelude::*;

#[derive(Default)]
pub struct Parts(Option<Mesh>);

impl Parts {
    fn add(&mut self, m: Mesh) {
        match &mut self.0 {
            Some(all) => {
                let _ = all.merge(&m);
            }
            None => self.0 = Some(m),
        }
    }

    /// Коробка: центр и полный размер.
    pub fn slab(&mut self, at: Vec3, size: Vec3) {
        self.turned(at, size, Quat::IDENTITY);
    }

    pub fn turned(&mut self, at: Vec3, size: Vec3, r: Quat) {
        self.add(Mesh::from(Cuboid::from_size(size)).transformed_by(Transform::from_translation(at).with_rotation(r)));
    }

    /// Труба от точки до точки.
    pub fn pipe(&mut self, a: Vec3, b: Vec3, radius: f32) {
        let d = b - a;
        let r = Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y));
        self.add(Mesh::from(Cylinder::new(radius, d.length()).mesh().resolution(8)).transformed_by(Transform::from_translation((a + b) / 2.0).with_rotation(r)));
    }

    /// Диск, лежащий на земле.
    pub fn disc(&mut self, at: Vec3, radius: f32, thick: f32) {
        self.add(Mesh::from(Cylinder::new(radius, thick).mesh().resolution(28)).translated_by(at));
    }

    pub fn ring(&mut self, at: Vec3, radius: f32, thick: f32) {
        self.add(Mesh::from(Torus { minor_radius: thick, major_radius: radius }.mesh().minor_resolution(8).major_resolution(16)).translated_by(at));
    }

    pub fn done(self) -> Option<Mesh> {
        self.0
    }
}
