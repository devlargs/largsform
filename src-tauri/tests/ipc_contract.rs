//! T034: IPC contract snapshots (contracts/ipc.md). The same JSON files are type-checked by
//! `src/lib/ipc.test.ts`, so Rust/TS drift fails CI.
//! Regenerate after an intentional contract change with `UPDATE_SNAPSHOTS=1 cargo test`.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::path::{Path, PathBuf};

use largsform_core::converter::{NoticeKind, OptionKind};
use largsform_core::error::{ConversionError, ErrorKind};
use largsform_core::format::{Format, SourceInfo};
use largsform_core::job::{ItemStatus, JobEvent, JobStatus, JobSummary};
use largsform_core::output::OutputFile;
use largsform_lib::commands::{AddFilesResult, NoticeGroup, Rejected, TargetInfo, TargetsResult};
use largsform_lib::state::SourceFile;
use serde::Serialize;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../specs/001-image-conversion-mvp/contracts/fixtures")
}

fn check(name: &str, value: &impl Serialize) {
    let actual = serde_json::to_string_pretty(value).expect("serialize") + "\n";
    let path = fixtures_dir().join(format!("{name}.json"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &actual).expect("write snapshot");
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot {}; run with UPDATE_SNAPSHOTS=1",
            path.display()
        )
    });
    assert_eq!(actual, expected, "IPC contract drift in {name}.json");
}

fn source() -> SourceFile {
    SourceFile {
        id: 1,
        path: PathBuf::from("/Users/me/Pictures/IMG_0001.heic"),
        name: "IMG_0001.heic".into(),
        info: SourceInfo {
            format: Format::Heic,
            size_bytes: 2_345_678,
            width: Some(4032),
            height: Some(3024),
            page_count: None,
            frame_count: None,
            has_alpha: Some(false),
        },
    }
}

fn output() -> OutputFile {
    OutputFile {
        path: PathBuf::from("/Users/me/Pictures/IMG_0001.jpg"),
        format: Format::Jpeg,
        source_ids: vec![1],
        page: None,
    }
}

#[test]
fn add_files_result() {
    check(
        "add-files-result",
        &AddFilesResult {
            added: vec![source()],
            duplicates: vec![PathBuf::from("/Users/me/Pictures/IMG_0002.heic")],
            rejected: vec![Rejected {
                path: PathBuf::from("/Users/me/notes.txt"),
                error: ConversionError::new(ErrorKind::Unsupported, "notes.txt"),
            }],
        },
    );
}

#[test]
fn targets_result() {
    check(
        "targets-result",
        &TargetsResult {
            targets: vec![
                TargetInfo {
                    format: Format::Jpeg,
                    applicable_to: vec![1, 2],
                    skipped: vec![3],
                    options: vec![OptionKind::Quality],
                    notices: vec![NoticeGroup {
                        kind: NoticeKind::TransparencyFlattened,
                        source_ids: vec![2],
                    }],
                },
                TargetInfo {
                    format: Format::Pdf,
                    applicable_to: vec![1, 2, 3],
                    skipped: vec![],
                    options: vec![OptionKind::PdfLayout],
                    notices: vec![],
                },
            ],
        },
    );
}

#[test]
fn job_events() {
    let events = vec![
        JobEvent::ItemStarted { source_id: 1 },
        JobEvent::ItemProgress {
            source_id: 1,
            progress: 0.5,
        },
        JobEvent::ItemFinished {
            source_id: 1,
            status: ItemStatus::Done,
            outputs: vec![output()],
            error: None,
            notices: vec![NoticeKind::FirstImageOnly],
        },
        JobEvent::ItemFinished {
            source_id: 2,
            status: ItemStatus::Failed,
            outputs: vec![],
            error: Some(
                ConversionError::new(ErrorKind::Corrupt, "broken.webp")
                    .with_detail("unexpected EOF"),
            ),
            notices: vec![],
        },
        JobEvent::JobFinished {
            job_id: 7,
            status: JobStatus::Completed,
            summary: JobSummary {
                succeeded: 1,
                failed: 1,
                skipped: 0,
                cancelled: 0,
            },
            combined_output: None,
        },
    ];
    check("job-events", &events);
}

#[test]
fn every_error_kind_and_notice() {
    let kinds = [
        ErrorKind::Unsupported,
        ErrorKind::Corrupt,
        ErrorKind::TooLarge,
        ErrorKind::ProtectedPdf,
        ErrorKind::SourceMissing,
        ErrorKind::OutputNotWritable,
        ErrorKind::DiskFull,
        ErrorKind::Cancelled,
        ErrorKind::Internal,
    ];
    let notices = [
        NoticeKind::TransparencyFlattened,
        NoticeKind::StylizedTrace,
        NoticeKind::MetadataDropped,
        NoticeKind::FirstFrameOnly,
        NoticeKind::FirstImageOnly,
        NoticeKind::ExternalSvgResourcesSkipped,
    ];
    let options = [
        OptionKind::Quality,
        OptionKind::PdfDpi,
        OptionKind::SvgScale,
        OptionKind::PdfLayout,
    ];
    let formats: Vec<Format> = Format::ALL.to_vec();
    check(
        "enums",
        &serde_json::json!({
            "errorKinds": kinds,
            "noticeKinds": notices,
            "optionKinds": options,
            "formats": formats,
        }),
    );
}
