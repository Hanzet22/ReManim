//! Scene — padanan `manim.scene.scene.Scene` (CE) dan
//! `InteractiveScene` (GL).

use remanim_core::mobject::Mobject;

use crate::animation::Animation;

/// Scene berisi mobjects yang tampil + urutan animasi.
#[derive(Debug, Default)]
pub struct Scene {
    /// Padanan `self.mobjects`.
    pub mobjects: Vec<Mobject>,
    /// Queue animasi dari `play()`.
    animations: Vec<Animation>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Padanan `self.add(mobject)`.
    pub fn add(&mut self, m: Mobject) {
        self.mobjects.push(m);
    }

    /// Padanan `self.play(anim)` — masukkan animasi ke queue.
    pub fn play(&mut self, anim: Animation) {
        self.animations.push(anim);
    }

    /// Total durasi seluruh animasi di queue (detik).
    pub fn total_duration(&self) -> f32 {
        self.animations.iter().map(|a| a.duration()).sum()
    }
}
