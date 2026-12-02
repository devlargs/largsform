//! Regenerates the synthetic test corpus in `tests/fixtures/samples/` (T028).
//! Every file is generated here from code, so the corpus has no third-party content.
//!
//!     cargo run -p largsform-core --example make_fixtures
#![allow(clippy::unwrap_used, clippy::expect_used)] // dev tool

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::gif::{GifEncoder, Repeat};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::tiff::TiffEncoder;
use image::{Delay, DynamicImage, Frame, ImageBuffer, ImageEncoder, Rgb, Rgba, RgbaImage};
use largsform_core::format::Format;
use largsform_core::metadata::{write_metadata, MetadataBundle};

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/samples")
}

fn save(name: &str, bytes: &[u8]) {
    let p = out_dir().join(name);
    fs::write(&p, bytes).expect("write");
    println!("{name:<24} {:>8} bytes", bytes.len());
}

/// A smooth, photo-like gradient with some texture (many distinct colors).
fn photo(w: u32, h: u32) -> image::RgbImage {
    ImageBuffer::from_fn(w, h, |x, y| {
        let fx = x as f32 / w as f32;
        let fy = y as f32 / h as f32;
        let n = ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) % 17) as f32;
        Rgb([
            (40.0 + 180.0 * fx + n) as u8,
            (60.0 + 140.0 * fy + n) as u8,
            (200.0 - 120.0 * fx * fy + n) as u8,
        ])
    })
}

/// An asymmetric marker so rotation/flip mistakes are visible: red block top-left.
fn marked_photo(w: u32, h: u32) -> image::RgbImage {
    let mut img = photo(w, h);
    for y in 0..h / 4 {
        for x in 0..w / 4 {
            img.put_pixel(x, y, Rgb([230, 20, 20]));
        }
    }
    img
}

fn logo(size: u32) -> RgbaImage {
    let c = size as f32 / 2.0;
    ImageBuffer::from_fn(size, size, |x, y| {
        let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
        if d < c * 0.45 {
            Rgba([31, 78, 140, 255])
        } else if d < c * 0.8 {
            Rgba([245, 180, 30, 255])
        } else {
            Rgba([0, 0, 0, 0])
        }
    })
}

fn jpeg(img: &image::RgbImage, q: u8) -> Vec<u8> {
    let mut buf = Vec::new();
    JpegEncoder::new_with_quality(&mut buf, q)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .expect("jpeg");
    buf
}

fn png(img: &DynamicImage) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    img.write_with_encoder(PngEncoder::new(&mut buf))
        .expect("png");
    buf.into_inner()
}

// ---------------------------------------------------------------------------------------------
// EXIF (little-endian TIFF) with camera, date and GPS tags
// ---------------------------------------------------------------------------------------------

struct Ifd {
    entries: Vec<(u16, u16, u32, Vec<u8>)>, // tag, type, count, value bytes
}

impl Ifd {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
    fn ascii(mut self, tag: u16, s: &str) -> Self {
        let mut v = s.as_bytes().to_vec();
        v.push(0);
        self.entries.push((tag, 2, v.len() as u32, v));
        self
    }
    fn short(mut self, tag: u16, n: u16) -> Self {
        self.entries.push((tag, 3, 1, n.to_le_bytes().to_vec()));
        self
    }
    fn long(mut self, tag: u16, n: u32) -> Self {
        self.entries.push((tag, 4, 1, n.to_le_bytes().to_vec()));
        self
    }
    fn bytes(mut self, tag: u16, b: &[u8]) -> Self {
        self.entries.push((tag, 1, b.len() as u32, b.to_vec()));
        self
    }
    fn rationals(mut self, tag: u16, r: &[(u32, u32)]) -> Self {
        let v: Vec<u8> = r
            .iter()
            .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
            .collect();
        self.entries.push((tag, 5, r.len() as u32, v));
        self
    }
    fn size(&self) -> u32 {
        let data: u32 = self
            .entries
            .iter()
            .map(|e| {
                if e.3.len() > 4 {
                    e.3.len() as u32 + (e.3.len() as u32 & 1)
                } else {
                    0
                }
            })
            .sum();
        2 + 12 * self.entries.len() as u32 + 4 + data
    }
    fn write(&mut self, out: &mut Vec<u8>) {
        self.entries.sort_by_key(|e| e.0);
        let start = out.len() as u32;
        let mut data_off = start + 2 + 12 * self.entries.len() as u32 + 4;
        let mut data = Vec::new();
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        for (tag, ty, count, value) in &self.entries {
            out.extend_from_slice(&tag.to_le_bytes());
            out.extend_from_slice(&ty.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
            if value.len() <= 4 {
                let mut v = value.clone();
                v.resize(4, 0);
                out.extend_from_slice(&v);
            } else {
                out.extend_from_slice(&data_off.to_le_bytes());
                data.extend_from_slice(value);
                if value.len() % 2 == 1 {
                    data.push(0);
                }
                data_off += value.len() as u32 + (value.len() as u32 & 1);
            }
        }
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&data);
    }
}

fn exif(orientation: u16, gps: bool) -> Vec<u8> {
    let mut exif_ifd = Ifd::new()
        .ascii(0x9003, "2026:06:01 09:30:00") // DateTimeOriginal
        .rationals(0x829A, &[(1, 250)]); // ExposureTime
    let mut gps_ifd = Ifd::new()
        .bytes(0x0000, &[2, 3, 0, 0]) // GPSVersionID
        .ascii(0x0001, "N")
        .rationals(0x0002, &[(14, 1), (35, 1), (2_400, 100)]) // 14°35'24" N (Manila)
        .ascii(0x0003, "E")
        .rationals(0x0004, &[(120, 1), (58, 1), (4_200, 100)]);
    // IFD0 has fixed entries; compute offsets of the sub-IFDs.
    let n_ifd0 = if gps { 6 } else { 5 };
    let ifd0_tmp = Ifd::new()
        .ascii(0x010F, "Largsform Test Camera")
        .ascii(0x0110, "LTC-1")
        .short(0x0112, orientation)
        .ascii(0x0131, "make_fixtures");
    let ifd0_size = ifd0_tmp.size() + 12 * (n_ifd0 - 4);
    let exif_off = 8 + ifd0_size;
    let gps_off = exif_off + exif_ifd.size();
    let mut ifd0 = ifd0_tmp.long(0x8769, exif_off);
    if gps {
        ifd0 = ifd0.long(0x8825, gps_off);
    }
    let mut out = b"II*\0".to_vec();
    out.extend_from_slice(&8u32.to_le_bytes());
    ifd0.write(&mut out);
    assert_eq!(out.len() as u32, exif_off);
    exif_ifd.write(&mut out);
    if gps {
        assert_eq!(out.len() as u32, gps_off);
        gps_ifd.write(&mut out);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Minimal ICC v2 RGB profile (matrix/TRC), so the corpus doesn't redistribute vendor profiles
// ---------------------------------------------------------------------------------------------

fn s15(v: f64) -> [u8; 4] {
    ((v * 65536.0).round() as i32).to_be_bytes()
}

fn xyz_tag(x: f64, y: f64, z: f64) -> Vec<u8> {
    [
        b"XYZ ".to_vec(),
        vec![0; 4],
        s15(x).to_vec(),
        s15(y).to_vec(),
        s15(z).to_vec(),
    ]
    .concat()
}

fn icc_profile(
    desc: &str,
    r: (f64, f64, f64),
    g: (f64, f64, f64),
    b: (f64, f64, f64),
    gamma: f64,
) -> Vec<u8> {
    let mut desc_tag = b"desc".to_vec();
    desc_tag.extend_from_slice(&[0; 4]);
    desc_tag.extend_from_slice(&((desc.len() + 1) as u32).to_be_bytes());
    desc_tag.extend_from_slice(desc.as_bytes());
    desc_tag.push(0);
    desc_tag.extend_from_slice(&[0; 12]); // unicode lang/count + scriptcode code/count
    desc_tag.extend_from_slice(&[0; 67]);
    let curv = [
        b"curv".to_vec(),
        vec![0; 4],
        1u32.to_be_bytes().to_vec(),
        (((gamma * 256.0).round()) as u16).to_be_bytes().to_vec(),
    ]
    .concat();
    let cprt = [
        b"text".to_vec(),
        vec![0; 4],
        b"CC0 - generated by Largsform make_fixtures\0".to_vec(),
    ]
    .concat();
    let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"desc", desc_tag),
        (b"cprt", cprt),
        (b"wtpt", xyz_tag(0.9642, 1.0, 0.8249)),
        (b"rXYZ", xyz_tag(r.0, r.1, r.2)),
        (b"gXYZ", xyz_tag(g.0, g.1, g.2)),
        (b"bXYZ", xyz_tag(b.0, b.1, b.2)),
        (b"rTRC", curv.clone()),
        (b"gTRC", curv.clone()),
        (b"bTRC", curv),
    ];
    let mut table = Vec::new();
    let mut data = Vec::new();
    let mut off = 128 + 4 + 12 * tags.len();
    for (sig, body) in &tags {
        table.extend_from_slice(*sig);
        table.extend_from_slice(&(off as u32).to_be_bytes());
        table.extend_from_slice(&(body.len() as u32).to_be_bytes());
        data.extend_from_slice(body);
        while data.len() % 4 != 0 {
            data.push(0);
        }
        off = 128 + 4 + 12 * tags.len() + data.len();
    }
    let total = 128 + 4 + table.len() + data.len();
    let mut h = vec![0u8; 128];
    h[0..4].copy_from_slice(&(total as u32).to_be_bytes());
    h[8..12].copy_from_slice(&[2, 0x10, 0, 0]); // v2.1
    h[12..16].copy_from_slice(b"mntr");
    h[16..20].copy_from_slice(b"RGB ");
    h[20..24].copy_from_slice(b"XYZ ");
    h[24..36].copy_from_slice(&[0x07, 0xEA, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]);
    h[36..40].copy_from_slice(b"acsp");
    h[68..72].copy_from_slice(&s15(0.9642));
    h[72..76].copy_from_slice(&s15(1.0));
    h[76..80].copy_from_slice(&s15(0.8249));
    let mut out = h;
    out.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&data);
    out
}

/// Display P3 primaries (D50-adapted), gamma 2.2 approximation of the sRGB curve.
fn display_p3_icc() -> Vec<u8> {
    icc_profile(
        "Largsform Test Display P3",
        (0.5151, 0.2412, -0.0011),
        (0.2920, 0.6922, 0.0419),
        (0.1571, 0.0666, 0.7841),
        2.2,
    )
}

// ---------------------------------------------------------------------------------------------

fn heic(img: &heifer::Image, meta: &heifer::Metadata, quality: u8) -> Vec<u8> {
    let opts = heifer::EncodeOptions::new().with_quality(quality);
    heifer::encode_with_metadata(img, meta, &opts).expect("heic")
}

fn heif_image_8(rgb: &image::RgbImage) -> heifer::Image {
    heifer::Image {
        width: rgb.width(),
        height: rgb.height(),
        bit_depth: 8,
        has_alpha: false,
        data: rgb
            .pixels()
            .flat_map(|p| [p[0], p[1], p[2], 255].map(u16::from))
            .collect(),
    }
}

fn main() {
    fs::create_dir_all(out_dir()).expect("mkdir");

    // JPG ------------------------------------------------------------------------------------
    let p = marked_photo(800, 600);
    save("photo.jpg", &jpeg(&p, 85));
    let bundle = MetadataBundle {
        exif: Some(exif(1, true)),
        icc: None,
        xmp: None,
    };
    save(
        "gps.jpg",
        &write_metadata(jpeg(&p, 85), Format::Jpeg, &bundle).expect("exif"),
    );
    // Orientation 6 = rotate 90° CW to display: store the pixels rotated 90° CCW.
    let stored = image::imageops::rotate270(&marked_photo(800, 600));
    let bundle = MetadataBundle {
        exif: Some(exif(6, false)),
        icc: None,
        xmp: None,
    };
    save(
        "rotated-6.jpg",
        &write_metadata(jpeg(&stored, 85), Format::Jpeg, &bundle).expect("exif"),
    );

    // PNG ------------------------------------------------------------------------------------
    let alpha = logo(256);
    save("alpha.png", &png(&DynamicImage::ImageRgba8(alpha.clone())));
    save("logo-flat.png", &png(&DynamicImage::ImageRgba8(logo(128))));
    save("logo-512.png", &png(&DynamicImage::ImageRgba8(logo(512))));
    save("wide.png", &png(&DynamicImage::ImageRgb8(photo(640, 200))));
    let p16: ImageBuffer<Rgb<u16>, Vec<u16>> = ImageBuffer::from_fn(320, 200, |x, y| {
        Rgb([(x * 204) as u16, (y * 327) as u16, 40_000])
    });
    save("png16.png", &png(&DynamicImage::ImageRgb16(p16)));
    save(
        "png-named.jpg",
        &png(&DynamicImage::ImageRgb8(photo(160, 120))),
    );

    // WebP -----------------------------------------------------------------------------------
    let wp = photo(640, 480);
    save(
        "photo.webp",
        &webp::Encoder::from_rgb(wp.as_raw(), 640, 480).encode(80.0),
    );
    save(
        "alpha.webp",
        &webp::Encoder::from_rgba(alpha.as_raw(), 256, 256).encode_lossless(),
    );
    {
        let config = webp::WebPConfig::new().expect("config");
        let frames: Vec<RgbaImage> = (0..3)
            .map(|i| {
                ImageBuffer::from_fn(96, 64, |x, _| Rgba([(x * 2 + i * 80) as u8, 90, 160, 255]))
            })
            .collect();
        let mut enc = webp::AnimEncoder::new(96, 64, &config);
        for (i, f) in frames.iter().enumerate() {
            enc.add_frame(webp::AnimFrame::from_rgba(
                f.as_raw(),
                96,
                64,
                i as i32 * 100,
            ));
        }
        save("animated.webp", &enc.encode());
    }

    // AVIF -----------------------------------------------------------------------------------
    {
        let enc = ravif::Encoder::new().with_quality(70.0).with_speed(8);
        let px: Vec<ravif::RGB8> = wp
            .pixels()
            .map(|p| ravif::RGB8::new(p[0], p[1], p[2]))
            .collect();
        save(
            "photo.avif",
            &enc.encode_rgb(ravif::Img::new(px.as_slice(), 640, 480))
                .expect("avif")
                .avif_file,
        );
        let px: Vec<ravif::RGBA8> = alpha
            .pixels()
            .map(|p| ravif::RGBA8::new(p[0], p[1], p[2], p[3]))
            .collect();
        save(
            "alpha.avif",
            &enc.encode_rgba(ravif::Img::new(px.as_slice(), 256, 256))
                .expect("avif")
                .avif_file,
        );
    }

    // HEIC -----------------------------------------------------------------------------------
    {
        let mut meta = heifer::Metadata::new();
        meta.exif = Some(exif(1, true));
        save(
            "iphone.heic",
            &heic(&heif_image_8(&marked_photo(480, 360)), &meta, 70),
        );
        // 10-bit Display P3, larger than 512 px so it is coded as a grid of tiles.
        let (w, h) = (1024u32, 640u32);
        let data: Vec<u16> = (0..h)
            .flat_map(|y| {
                (0..w).flat_map(move |x| [(x * 1023 / w) as u16, (y * 1023 / h) as u16, 700, 1023])
            })
            .collect();
        let img10 = heifer::Image {
            width: w,
            height: h,
            bit_depth: 10,
            has_alpha: false,
            data,
        };
        let mut meta = heifer::Metadata::new();
        meta.exif = Some(exif(1, false));
        meta.icc_profile = Some(display_p3_icc());
        save("iphone-10bit-p3.heic", &heic(&img10, &meta, 60));
        save(
            "android.heif",
            &heic(
                &heif_image_8(&photo(400, 300)),
                &heifer::Metadata::new(),
                70,
            ),
        );
    }

    // TIFF -----------------------------------------------------------------------------------
    {
        let t = photo(400, 300);
        let mut buf = Cursor::new(Vec::new());
        TiffEncoder::new(&mut buf)
            .write_image(t.as_raw(), 400, 300, image::ExtendedColorType::Rgb8)
            .expect("tiff");
        save("photo.tiff", &buf.into_inner());
        save(
            "multipage.tiff",
            &multipage_tiff(&[photo(200, 150), marked_photo(200, 150)]),
        );
    }

    // GIF ------------------------------------------------------------------------------------
    {
        let mut buf = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut buf);
            enc.encode_frame(Frame::new(logo(128))).expect("gif");
        }
        save("static.gif", &buf);
        let mut buf = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut buf);
            enc.set_repeat(Repeat::Infinite).expect("repeat");
            for i in 0..4u32 {
                let f = ImageBuffer::from_fn(64, 64, |x, y| {
                    if (x + y + i * 16) % 32 < 16 {
                        Rgba([200, 40, 40, 255])
                    } else {
                        Rgba([255, 255, 255, 255])
                    }
                });
                enc.encode_frame(Frame::from_parts(
                    f,
                    0,
                    0,
                    Delay::from_numer_denom_ms(100, 1),
                ))
                .expect("frame");
            }
        }
        save("animated.gif", &buf);
    }

    // SVG ------------------------------------------------------------------------------------
    save(
        "icon.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
  <rect width="64" height="64" rx="12" fill="#1f4e8c"/>
  <circle cx="32" cy="32" r="18" fill="#f5b41e"/>
  <text x="32" y="38" font-family="sans-serif" font-size="16" text-anchor="middle" fill="#1a2230">L</text>
</svg>
"##,
    );
    save(
        "no-size.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 80">
  <rect width="120" height="80" fill="#e6eaf0"/>
  <path d="M10 70 L60 10 L110 70 Z" fill="#a3262a"/>
</svg>
"##,
    );
    save(
        "remote-href.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100" height="100">
  <rect width="100" height="100" fill="#1e6b3a"/>
  <image href="http://example.invalid/tracker.png" width="50" height="50"/>
  <image xlink:href="file:///etc/hosts" x="50" y="50" width="50" height="50"/>
</svg>
"##,
    );
}

/// Two-page baseline RGB TIFF (the `image` crate's encoder writes one page only).
fn multipage_tiff(pages: &[image::RgbImage]) -> Vec<u8> {
    let mut out = b"II*\0".to_vec();
    out.extend_from_slice(&0u32.to_le_bytes()); // patched below
    let mut prev_next_ptr = 4usize;
    for p in pages {
        let strip_off = out.len() as u32;
        out.extend_from_slice(p.as_raw());
        if out.len() % 2 == 1 {
            out.push(0);
        }
        let bps_off = out.len() as u32;
        for _ in 0..3 {
            out.extend_from_slice(&8u16.to_le_bytes());
        }
        let ifd_off = out.len() as u32;
        out[prev_next_ptr..prev_next_ptr + 4].copy_from_slice(&ifd_off.to_le_bytes());
        let entries: [(u16, u16, u32, u32); 9] = [
            (256, 4, 1, p.width()),
            (257, 4, 1, p.height()),
            (258, 3, 3, bps_off),
            (259, 3, 1, 1),
            (262, 3, 1, 2),
            (273, 4, 1, strip_off),
            (277, 3, 1, 3),
            (278, 4, 1, p.height()),
            (279, 4, 1, p.as_raw().len() as u32),
        ];
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for (tag, ty, count, value) in entries {
            out.extend_from_slice(&tag.to_le_bytes());
            out.extend_from_slice(&ty.to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
            if ty == 3 && count == 1 {
                out.extend_from_slice(&(value as u16).to_le_bytes());
                out.extend_from_slice(&[0, 0]);
            } else {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        prev_next_ptr = out.len();
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out
}
