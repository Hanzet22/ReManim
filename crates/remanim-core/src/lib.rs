//! ReManim core — port gabungan ManimCE + ManimGL ke Rust.
//!
//! Modul utama:
//! - [`point`]: tipe koordinat (padanan array NumPy di Manim)
//! - [`mobject`]: Mobject & VMobject
//! - [`bezier`]: utilitas kurva bezier
//! - [`shapes`]: shapes dasar (Line, Circle, Square, ...)
//! - [`align`]: align data antar VMobject (inti `Transform`)
//! - [`rate_functions`]: fungsi easing untuk animasi

pub mod align;
pub mod bezier;
pub mod mobject;
pub mod point;
pub mod rate_functions;
pub mod shapes;
pub mod three;

pub use align::align_data;
pub use glam::Vec3;
pub use mobject::{Mobject, Rgba, VMobject};
pub use point::Point3D;
pub use shapes::{circle, line, rectangle, square};
pub use three::{sort_by_depth, Camera3D};
