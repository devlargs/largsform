//! T025: output naming and collision handling (FR-018).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use largsform_core::format::Format;
use largsform_core::output::{NameReservations, StagedOutput};

fn stage(dir: &std::path::Path, stem: &str, page: Option<u32>, f: Format) -> StagedOutput {
    let mut s = StagedOutput::create(dir, stem, page, f, None).expect("create");
    s.write_all(stem.as_bytes()).expect("write");
    s
}

#[test]
fn collision_sequence() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("x.jpg"), b"existing").expect("seed");
    let mut r = NameReservations::new();
    let a = stage(dir.path(), "x", None, Format::Jpeg)
        .commit(&mut r, vec![1])
        .expect("commit");
    let b = stage(dir.path(), "x", None, Format::Jpeg)
        .commit(&mut r, vec![2])
        .expect("commit");
    assert_eq!(
        a.path.file_name().and_then(|n| n.to_str()),
        Some("x (1).jpg")
    );
    assert_eq!(
        b.path.file_name().and_then(|n| n.to_str()),
        Some("x (2).jpg")
    );
    assert_eq!(
        std::fs::read(dir.path().join("x.jpg")).expect("read"),
        b"existing"
    );
}

#[test]
fn batch_reservations_for_same_stem() {
    // a.heic and a.webp both → JPG in one batch.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut r = NameReservations::new();
    let first = stage(dir.path(), "a", None, Format::Jpeg)
        .commit(&mut r, vec![1])
        .expect("commit");
    let second = stage(dir.path(), "a", None, Format::Jpeg)
        .commit(&mut r, vec![2])
        .expect("commit");
    assert!(first.path.ends_with("a.jpg"));
    assert!(second.path.ends_with("a (1).jpg"));
    assert_eq!(std::fs::read(&first.path).expect("read"), b"a");
}

#[test]
fn page_naming() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut r = NameReservations::new();
    for p in 1..=3 {
        let out = stage(dir.path(), "doc", Some(p), Format::Png)
            .commit(&mut r, vec![1])
            .expect("commit");
        assert_eq!(out.page, Some(p));
        assert!(out.path.ends_with(format!("doc-page-{p}.png")));
    }
}

#[cfg(unix)]
#[test]
fn committed_files_have_regular_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let s = stage(dir.path(), "p", None, Format::Png);
    let staging_mode = std::fs::metadata(s.staging_path().expect("path"))
        .expect("meta")
        .permissions()
        .mode();
    assert_eq!(staging_mode & 0o077, 0, "staging file must be owner-only");
    let out = s
        .commit(&mut NameReservations::new(), vec![1])
        .expect("commit");
    let mode = std::fs::metadata(&out.path)
        .expect("meta")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o644);
}
