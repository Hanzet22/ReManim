//! ReManim core — port gabungan ManimCE + ManimGL ke Rust.
//!
//! Modul utama:
//! - [`point`]: tipe koordinat (padanan array NumPy di Manim)
//! - [`mobject`]: Mobject & VMobject
//! - [`bezier`]: utilitas kurva bezier
//! - [`rate_functions`]: fungsi easing untuk animasi

pub mod bezier;
pub mod mobject;
pub mod point;
pub mod rate_functions;

pub use glam::Vec3;
pub use mobject::{Mobject, VMobject};
pub use point::Point3D;
