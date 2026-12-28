//! ReManim CLI.
//!
//! Subcommands:
//! - `demo`                        : render 3 frame PNG dari demo scene
//! - `render [out.mp4]`            : render seluruh timeline demo scene jadi MP4 (ffmpeg)
//! - `math [formula] [out.png]`    : render formula LaTeX/KaTeX/MathML jadi PNG
//! - `text [string] [out.png]`     : render teks biasa jadi PNG (multi-baris via \n)
//! - `formula`                     : demo scene MathTex + Write animation
//! - `matrix [out.png]`            : demo matriks pmatrix + cases + determinant
//! - `3d [out.png]`                : demo scene 3D (axes + sphere + cube) via kamera orbit
//! - `orbit [out.mp4]`             : orbit kamera mengelilingi sphere -> MP4
//! - `morph [out.mp4]`             : demo morph rectangle -> circle 3 detik (TransformMatchingShapes)
//! - `font <family> [text] [out.png]` : demo custom font (FontSpec + fallback chain)
//! - `latex-external [formula] [out.png]` : compile via LaTeX eksternal (latex+dvipng)
//! - `gpu-probe`                   : deteksi backend GPU + hasil resolve(Auto)
//! - `demo-gpu [out.png]`          : render frame demo scene via RenderPipeline (Auto GPU/CPU)
//! - `photo [out] [preset] [transparent]` : still photo preset kualitas (ala manim -ql..-qk)
//! - `frames [dir] [preset]`       : 12 frame demo scene sebagai sekuens PNG
//! - `gif [out.gif] [preset]`      : demo scene -> GIF animasi (ffmpeg dua pass)
//! - `prog <lang> <source|@file> [out.png]` : jalankan program matematika eksternal
//! - `prog --list`                 : status deteksi bahasa (haskell/j/k/lean/pascal/perl)
//! - `align [out.png]`             : demo environment LaTeX `align` (dua baris equation)
//! - `version`                     : info versi

use remanim_core::mobject::Rgba;
use remanim_core::point::{Point3D, DOWN, UP};
use remanim_core::shapes::{circle, square};
use remanim_core::three::{box3d, dot3d, sphere, three_d_axes, Camera3D};
use remanim_gpu::dispatch::{BackendChoice, RenderPipeline, ResolvedBackend};
use remanim_math::{
    ExternalLatex, FontSpec, MathSource, MathTex, MathTextRenderer, ReMathRenderer, TextRenderer,
};
use remanim_prog::{registry, result_to_vmobject};
use remanim_render::{
    write_frame_sequence, FrameSize, PhotoOptions, PhotoRenderer, QualityPreset, RasterRenderer,
    VideoFormat, VideoWriter,
};
use remanim_scene::animation::builders;
use remanim_scene::Scene;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("demo") => cmds1::cmd_demo(),
        Some("render") => cmds1::cmd_render(args.get(1).map(|s| s.as_str())),
        Some("math") => cmds1::cmd_math(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("text") => cmds1::cmd_text(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("formula") => cmds1::cmd_formula(),
        Some("matrix") => cmds1::cmd_matrix(args.get(1).map(|s| s.as_str())),
        Some("3d") => cmds2::cmd_3d(args.get(1).map(|s| s.as_str())),
        Some("orbit") => cmds2::cmd_orbit(args.get(1).map(|s| s.as_str())),
        Some("morph") => cmds2::cmd_morph(args.get(1).map(|s| s.as_str())),
        Some("font") => cmds2::cmd_font(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
            args.get(3).map(|s| s.as_str()),
        ),
        Some("latex-external") => cmds2::cmd_latex_external(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("gpu-probe") => cmds3::cmd_gpu_probe(),
        Some("demo-gpu") => cmds3::cmd_demo_gpu(args.get(1).map(|s| s.as_str())),
        Some("photo") => cmds3::cmd_photo(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
            args.get(3).map(|s| s.as_str()),
        ),
        Some("frames") => cmds3::cmd_frames(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("gif") => cmds3::cmd_gif(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("prog") => cmds3::cmd_prog(&args[1..]),
        Some("align") => cmds3::cmd_align(args.get(1).map(|s| s.as_str())),
        Some("version") | Some("--version") | Some("-V") => cmd_version(),
        _ => help(),
    }
}

fn help() {
    println!("remanim — port gabungan ManimCE + ManimGL ke Rust");
    println!();
    println!("Pemakaian:");
    println!("  remanim demo                    render 3 frame PNG demo scene");
    println!("  remanim render [out.mp4]        render demo scene jadi video MP4 (via ffmpeg)");
    println!("  remanim math [formula] [out.png] render formula math jadi PNG");
    println!("                                  (mulai dengan '<' = MathML, default LaTeX)");
    println!("  remanim text [string] [out.png] render teks biasa jadi PNG");
    println!("  remanim formula                 demo scene MathTex + Write animation");
    println!("  remanim matrix [out.png]        demo matriks (pmatrix + cases + determinant)");
    println!("  remanim 3d [out.png]            demo scene 3D: axes + sphere + cube + arrow");
    println!("  remanim orbit [out.mp4]         orbit kamera mengelilingi sphere (MP4)");
    println!("  remanim morph [out.mp4]         morph rectangle -> circle 3 detik (MP4)");
    println!("  remanim font <family> [text] [out.png]");
    println!("                                  render dengan custom font (nama/path + fallback)");
    println!("  remanim latex-external [formula] [out.png]");
    println!("                                  compile via LaTeX eksternal (latex + dvipng)");
    println!("  remanim gpu-probe               deteksi backend GPU + resolve(Auto)");
    println!("  remanim demo-gpu [out.png]      render demo scene via RenderPipeline");
    println!("                                  (Auto: OpenGL -> Vulkan -> fallback CPU)");
    println!("  remanim photo [out] [preset] [transparent]");
    println!("                                  still photo demo scene; preset low|medium|high|ultra");
    println!("                                  (alias ql|qm|qh|qk), flag \"transparent\" = PNG alpha");
    println!("  remanim frames [dir] [preset]   12 frame demo scene -> sekuens PNG prefix \"remanim\"");
    println!("  remanim gif [out.gif] [preset]  demo scene -> GIF animasi (via ffmpeg)");
    println!("  remanim prog <lang> <source|@file> [out.png]");
    println!("                                  jalankan program matematika (haskell/j/k/lean/pascal/perl);");
    println!("                                  \"@path\" = baca kode dari file; out.png = render \"= nilai\"");
    println!("  remanim prog --list             status deteksi tool semua bahasa");
    println!("  remanim align [out.png]         demo environment LaTeX align (dua baris equation)");
    println!("  remanim version                 info versi");
}

fn cmd_version() {
    println!("remanim v{}", env!("CARGO_PKG_VERSION"));
    println!(
        "crates: remanim-core, remanim-math, remanim-render, remanim-scene, \
         remanim-gpu, remanim-prog, remanim-cli"
    );
}

/// Formula demo: rumus kuadrat klasik.
const DEFAULT_FORMULA: &str = r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}";

mod cmds1;
mod cmds2;
mod cmds3;
