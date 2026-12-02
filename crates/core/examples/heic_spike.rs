//! T038 spike (research R5): decode quality and speed of `heifer` on a 12 MP HEIC.
//!     cargo run --release -p largsform-core --example heic_spike
#![allow(clippy::unwrap_used, clippy::expect_used)] // dev tool

use std::time::Instant;

fn main() {
    let (w, h) = (4032u32, 3024u32);
    let rgba: Vec<u8> = (0..h)
        .flat_map(|y| {
            (0..w).flat_map(move |x| {
                [
                    (x * 255 / w) as u8,
                    (y * 255 / h) as u8,
                    ((x ^ y) & 0xFF) as u8 / 4 + 100,
                    255,
                ]
            })
        })
        .collect();
    let heic = heifer::encode_rgba8(w, h, &rgba, &heifer::EncodeOptions::new().with_quality(90))
        .expect("encode");
    println!("12 MP HEIC: {} KB", heic.len() / 1024);
    let mut best = f64::MAX;
    let mut decoded = None;
    for _ in 0..3 {
        let t = Instant::now();
        let img = heifer::decode(&heic).expect("decode");
        best = best.min(t.elapsed().as_secs_f64());
        decoded = Some(img);
    }
    let img = decoded.expect("decoded");
    let mse: f64 = rgba
        .chunks_exact(4)
        .zip(img.data.chunks_exact(4))
        .flat_map(|(a, b)| (0..3).map(move |i| (f64::from(a[i]) - f64::from(b[i])).powi(2)))
        .sum::<f64>()
        / (f64::from(w) * f64::from(h) * 3.0);
    let psnr = 10.0 * (255.0f64 * 255.0 / mse).log10();
    println!(
        "decode best of 3: {best:.3} s, PSNR vs source {psnr:.1} dB ({}x{}, {}-bit)",
        img.width, img.height, img.bit_depth
    );
}
