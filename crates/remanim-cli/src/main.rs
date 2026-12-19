use remanim_core::rate_functions;

fn main() {
    println!("remanim v0.1.0 — port gabungan ManimCE + ManimGL ke Rust");
    println!("sanity check rate functions:");
    for t in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        println!("  smooth({t}) = {:.4}", rate_functions::smooth(t));
    }
    println!("CLI render menyusul: `remanim render <scene> -o out.mp4`");
}
