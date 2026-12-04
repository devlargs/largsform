//! T025: staging files, crash cleanup journal, and source safety (Constitution I v1.0.1, IV).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::path::Path;

use largsform_core::format::Format;
use largsform_core::output::{NameReservations, StagedOutput, StagingJournal, STAGING_PREFIX};

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .expect("read_dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    v.sort();
    v
}

#[test]
fn dropped_staged_output_leaves_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = tempfile::tempdir().expect("tempdir");
    let journal = StagingJournal::open(data.path().join("staging-journal.txt")).expect("journal");
    {
        let mut s = StagedOutput::create(dir.path(), "a", None, Format::Png, Some(journal.clone()))
            .expect("create");
        s.write_all(b"partial").expect("write");
        let name = s
            .staging_path()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_owned);
        assert!(name.is_some_and(|n| n.starts_with(STAGING_PREFIX)));
        assert_eq!(journal.entries().expect("entries").len(), 1);
    }
    assert!(files_in(dir.path()).is_empty());
    assert!(journal.entries().expect("entries").is_empty());
}

#[test]
fn commit_removes_journal_entry_and_keeps_existing_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = tempfile::tempdir().expect("tempdir");
    let journal = StagingJournal::open(data.path().join("j.txt")).expect("journal");
    let existing = dir.path().join("a.png");
    std::fs::write(&existing, b"original").expect("seed");
    let mtime = std::fs::metadata(&existing)
        .and_then(|m| m.modified())
        .expect("mtime");

    let mut s = StagedOutput::create(dir.path(), "a", None, Format::Png, Some(journal.clone()))
        .expect("create");
    s.write_all(b"new").expect("write");
    let out = s
        .commit(&mut NameReservations::new(), vec![7])
        .expect("commit");

    assert!(out.path.ends_with("a (1).png"));
    assert_eq!(out.source_ids, vec![7]);
    assert_eq!(std::fs::read(&existing).expect("read"), b"original");
    assert_eq!(
        std::fs::metadata(&existing)
            .and_then(|m| m.modified())
            .expect("mtime"),
        mtime
    );
    assert!(journal.entries().expect("entries").is_empty());
    assert_eq!(files_in(dir.path()), vec!["a (1).png", "a.png"]);
}

#[test]
fn journal_cleans_up_after_simulated_crash() {
    let dir = tempfile::tempdir().expect("tempdir");
    let data = tempfile::tempdir().expect("tempdir");
    let journal_path = data.path().join("staging-journal.txt");
    let journal = StagingJournal::open(&journal_path).expect("journal");

    // Simulate a crash: the staging file exists and is journaled, but Drop never runs.
    let mut s = StagedOutput::create(dir.path(), "a", None, Format::Jpeg, Some(journal.clone()))
        .expect("create");
    s.write_all(b"half").expect("write");
    std::mem::forget(s);
    // A user file that must never be deleted, even if it somehow ends up in the journal.
    let user_file = dir.path().join("holiday.jpg");
    std::fs::write(&user_file, b"keep me").expect("seed");
    std::fs::OpenOptions::new()
        .append(true)
        .open(&journal_path)
        .and_then(|mut f| {
            std::io::Write::write_all(&mut f, format!("{}\n", user_file.display()).as_bytes())
        })
        .expect("append");

    // Next launch.
    let reopened = StagingJournal::open(&journal_path).expect("journal");
    assert_eq!(reopened.cleanup_all().expect("cleanup"), 1);
    assert_eq!(files_in(dir.path()), vec!["holiday.jpg"]);
    assert!(reopened.entries().expect("entries").is_empty());
}

#[test]
fn unwritable_folder_is_reported() {
    let missing = std::env::temp_dir()
        .join("largsform-does-not-exist")
        .join("nested");
    let err = StagedOutput::create(&missing, "a", None, Format::Png, None).expect_err("must fail");
    assert_eq!(
        err.kind,
        largsform_core::error::ErrorKind::OutputNotWritable
    );
    assert!(err.message.contains("nested"));
}
