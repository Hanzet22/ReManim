//! Scene — padanan `manim.scene.scene.Scene` (CE) dan
//! `InteractiveScene` (GL).

use remanim_core::mobject::VMobject;

use crate::animation::{build_frame_mobjects, Animation};

/// Scene berisi mobjects yang tampil + urutan animasi.
#[derive(Debug, Default, Clone)]
pub struct Scene {
    /// Padanan `self.mobjects`.
    pub mobjects: Vec<VMobject>,
    /// Queue animasi dari `play()`.
    animations: Vec<Animation>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Padanan `self.add(mobject)`.
    pub fn add(&mut self, m: VMobject) {
        self.mobjects.push(m);
    }

    /// Padanan `self.remove(mobject)`.
    pub fn remove(&mut self, index: usize) -> Option<VMobject> {
        if index < self.mobjects.len() {
            Some(self.mobjects.remove(index))
        } else {
            None
        }
    }

    /// Padanan `self.play(anim)` — masukkan animasi ke queue.
    pub fn play(&mut self, anim: Animation) {
        self.animations.push(anim);
    }

    /// Total durasi seluruh animasi di queue (detik).
    pub fn total_duration(&self) -> f32 {
        self.animations.iter().map(|a| a.duration()).sum()
    }

    /// Ambil queue animasi (untuk renderer).
    pub fn animations(&self) -> &[Animation] {
        &self.animations
    }

    /// Ambil state mobjects pada waktu `t` (detik) relatif ke awal
    /// queue animasi. Dipakai renderer untuk render frame-by-frame.
    ///
    /// Jika `t` berada di dalam durasi suatu animasi, mobjects
    /// dikembalikan pada kondisi interpolasi animasi tersebut.
    pub fn mobjects_at_time(&self, t: f32) -> Vec<VMobject> {
        build_frame_mobjects(&self.mobjects, &self.animations, t)
    }
}
