//! ReManim core — port gabungan ManimCE + ManimGL ke Rust.
//!
//! Modul utama:
//! - [`point`]: tipe koordinat (padanan array NumPy di Manim)
//! - [`mobject`]: Mobject & VMobject
//! - [`bezier`]: utilitas kurva bezier
//! - [`shapes`]: shapes dasar (Line, Circle, Square, ...)
//! - [`mobjects`]: mobjects pola Manim (Arrow, CurvedArrow, DashedLine,
//!   Dot, Brace, Star, Angle, ...)
//! - [`colors`]: palet warna Manim + util warna
//! - [`axes`]: NumberLine & Axes (label digit geometris bawaan)
//! - [`graphs`]: ParametricFunction & util numerik (Simpson, dll)
//! - [`value_tracker`]: ValueTracker untuk animasi parameter
//! - [`align`]: align data antar VMobject (inti `Transform`)
//! - [`rate_functions`]: fungsi easing untuk animasi
//! - [`vectorfield`]: VectorField — bidang vektor panah 2D
//!   (padanan `ArrowVectorField` ManimCE)

pub mod align;
pub mod axes;
pub mod bezier;
pub mod colors;
pub mod graphs;
pub mod mobject;
pub mod mobjects;
pub mod point;
pub mod rate_functions;
pub mod shapes;
pub mod three;
pub mod value_tracker;
pub mod vectorfield;

pub use align::align_data;
pub use axes::{Axes, NumberLine};
pub use colors::{color_by_name, color_gradient, hex_to_rgb, interpolate_color, rgb_to_hex};
pub use glam::Vec3;
pub use graphs::{
    central_difference, parametric_function, plot_function, root_find_bisection,
    simpson_integral,
};
pub use mobject::{Mobject, Rgba, VMobject};
pub use mobjects::{
    arc_between_points, arrow, brace, curved_arrow, curved_double_arrow, dashed_line,
    dashed_vmobject, dot, dot_with_border, double_arrow, ellipse, star, DEFAULT_DASH_LENGTH,
    DEFAULT_DOT_RADIUS,
};
pub use point::Point3D;
pub use shapes::{circle, line, rectangle, square};
pub use three::{sort_by_depth, Camera3D};
pub use value_tracker::ValueTracker;
pub use vectorfield::{
    linear_length_func, sqrt_length_func, vector_field, VectorField, DEFAULT_COLOR_GRADIENT,
    DEFAULT_STEP_LENGTH, DEFAULT_VECTOR_FIELD_STROKE_WIDTH,
};
