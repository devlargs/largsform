//! Format sniffing and the EXIF orientation patcher must never panic (Constitution I).
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = largsform_core::format::detect_bytes(data);
    let mut exif = data.to_vec();
    let _ = largsform_core::metadata::reset_orientation(&mut exif);
    let _ = largsform_core::metadata::read_orientation(data);
    let mut bundle = largsform_core::metadata::MetadataBundle::default();
    bundle.set_exif_from_container(data);
});
