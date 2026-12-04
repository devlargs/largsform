//! T039 benchmark (research R4): ravif encode time on a 12 MP photo-like image per speed.
//!     cargo run --release -p largsform-core --example avif_bench
#![allow(clippy::unwrap_used, clippy::expect_used)] // dev tool

use std::time::Instant;

fn main() {
    let (w, h) = (4032usize, 3024usize);
    let px: Vec<ravif::RGB8> = (0..h)
        .flat_map(|y| {
            (0..w).map(move |x| {
                let n = ((x * 73_856_093) ^ (y * 19_349_663)) % 23;
                ravif::RGB8::new(
                    (x * 255 / w + n) as u8,
                    (y * 255 / h) as u8,
                    (((x / 7) ^ (y / 5)) & 0x7F) as u8 + 60,
                )
            })
        })
        .collect();
    let exif = b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec();
    for speed in [6u8, 8, 10] {
        let t = Instant::now();
        let out = ravif::Encoder::new()
            .with_quality(90.0)
            .with_speed(speed)
            .with_exif(exif.clone())
            .encode_rgb(ravif::Img::new(px.as_slice(), w, h))
            .expect("encode");
        let has_exif = heifer::read_metadata(&out.avif_file)
            .ok()
            .and_then(|m| m.exif)
            .is_some();
        println!(
            "speed {speed:>2}: {:.2} s, {} KB, EXIF embedded: {has_exif}",
            t.elapsed().as_secs_f64(),
            out.avif_file.len() / 1024
        );
    }
}
