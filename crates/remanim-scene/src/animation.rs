//! Animation primitives. Padanan `manim.animation`.

use remanim_core::rate_functions;

/// Fungsi easing animasi.
pub type RateFn = fn(f32) -> f32;

/// Animasi dasar.
#[derive(Debug, Clone)]
pub enum Animation {
    /// Padanan `Create` / `ShowCreation` (GL).
    Create {
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Transform`.
    Transform {
        duration: f32,
        rate_fn: RateFn,
    },
    FadeIn { duration: f32, rate_fn: RateFn },
    FadeOut { duration: f32, rate_fn: RateFn },
    Wait { duration: f32 },
}

impl Animation {
    pub fn duration(&self) -> f32 {
        match self {
            Animation::Wait { duration }
            | Animation::Create { duration, .. }
            | Animation::Transform { duration, .. }
            | Animation::FadeIn { duration, .. }
            | Animation::FadeOut { duration, .. } => *duration,
        }
    }
}

impl Default for &Animation {
    fn default() -> Self {
        unreachable!()
    }
}

/// Helper konstruksi dengan rate function default Manim (`smooth`).
pub mod builders {
    use super::*;

    pub fn create(duration: f32) -> Animation {
        Animation::Create { duration, rate_fn: rate_functions::smooth }
    }

    pub fn transform(duration: f32) -> Animation {
        Animation::Transform { duration, rate_fn: rate_functions::smooth }
    }

    pub fn fade_in(duration: f32) -> Animation {
        Animation::FadeIn { duration, rate_fn: rate_functions::smooth }
    }

    pub fn fade_out(duration: f32) -> Animation {
        Animation::FadeOut { duration, rate_fn: rate_functions::smooth }
    }
}
