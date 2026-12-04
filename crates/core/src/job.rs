//! Conversion jobs (data-model `ConversionJob`/`ConversionItem`, contracts/ipc.md `JobEvent`).
//!
//! Guarantees:
//! - exactly one `ItemFinished` per item, after its `ItemStarted` (if it started);
//! - `JobFinished` is always the last event;
//! - a panic inside a converter fails only that item (Constitution I, research R15);
//! - after cancellation no new item starts and cancelled items produce no output (SC-007).

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::converter::{CancelToken, ConversionOptions, ConvertCtx, NoticeKind};
use crate::error::{ConversionError, ErrorKind};
use crate::format::Format;
use crate::output::{NameReservations, OutputFile, SourceId, StagedOutput, StagingJournal};
use crate::registry::Registry;

pub type JobId = u64;

/// One source file in a job.
#[derive(Debug, Clone)]
pub struct JobItem {
    pub source_id: SourceId,
    pub path: PathBuf,
    pub format: Format,
}

/// A conversion request: one target for all items (FR-022). Item order is the PDF page order
/// for combined PDF output.
#[derive(Debug, Clone)]
pub struct JobSpec {
    pub id: JobId,
    pub items: Vec<JobItem>,
    pub target: Format,
    pub options: ConversionOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemStatus {
    Done,
    Failed,
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct JobSummary {
    pub succeeded: u32,
    pub failed: u32,
    pub skipped: u32,
    pub cancelled: u32,
}

impl JobSummary {
    fn count(&mut self, s: ItemStatus) {
        match s {
            ItemStatus::Done => self.succeeded += 1,
            ItemStatus::Failed => self.failed += 1,
            ItemStatus::Cancelled => self.cancelled += 1,
            ItemStatus::Skipped => self.skipped += 1,
        }
    }
}

/// Events streamed to the UI (contracts/ipc.md).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum JobEvent {
    #[serde(rename_all = "camelCase")]
    ItemStarted { source_id: SourceId },
    #[serde(rename_all = "camelCase")]
    ItemProgress { source_id: SourceId, progress: f32 },
    #[serde(rename_all = "camelCase")]
    ItemFinished {
        source_id: SourceId,
        status: ItemStatus,
        outputs: Vec<OutputFile>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<ConversionError>,
        notices: Vec<NoticeKind>,
    },
    #[serde(rename_all = "camelCase")]
    JobFinished {
        job_id: JobId,
        status: JobStatus,
        summary: JobSummary,
        #[serde(skip_serializing_if = "Option::is_none")]
        combined_output: Option<OutputFile>,
    },
}

/// Cancellation handles for a job and each of its items.
#[derive(Debug, Clone)]
pub struct JobControl {
    job: CancelToken,
    items: HashMap<SourceId, CancelToken>,
}

impl JobControl {
    pub fn new(spec: &JobSpec) -> Self {
        let job = CancelToken::new();
        let items = spec
            .items
            .iter()
            .map(|i| (i.source_id, job.child()))
            .collect();
        Self { job, items }
    }

    pub fn cancel_job(&self) {
        self.job.cancel();
    }

    pub fn cancel_item(&self, id: SourceId) {
        if let Some(t) = self.items.get(&id) {
            t.cancel();
        }
    }

    pub fn job_token(&self) -> &CancelToken {
        &self.job
    }

    pub fn item_token(&self, id: SourceId) -> CancelToken {
        self.items
            .get(&id)
            .cloned()
            .unwrap_or_else(|| self.job.child())
    }
}

/// Runs jobs against a registry.
pub struct JobRunner {
    registry: Arc<Registry>,
    journal: Option<Arc<StagingJournal>>,
    parallelism: usize,
}

type EventSink = Arc<dyn Fn(JobEvent) + Send + Sync>;

impl JobRunner {
    pub fn new(registry: Arc<Registry>, journal: Option<Arc<StagingJournal>>) -> Self {
        let parallelism = std::thread::available_parallelism().map_or(2, |n| n.get());
        Self {
            registry,
            journal,
            parallelism,
        }
    }

    /// Overrides the number of items converted at once (default: CPU count).
    #[must_use]
    pub fn with_parallelism(mut self, n: usize) -> Self {
        self.parallelism = n.max(1);
        self
    }

    pub fn registry(&self) -> &Arc<Registry> {
        &self.registry
    }

    /// Runs `job` to completion on the calling thread, emitting events. Blocking.
    pub fn run(
        &self,
        job: &JobSpec,
        control: &JobControl,
        events: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> JobSummary {
        let events: EventSink = Arc::new(events);
        let mut summary = JobSummary::default();
        let reservations = Mutex::new(NameReservations::new());

        // Items already in the target format are skipped up front (US2 scenario 4).
        let mut runnable = Vec::new();
        for item in &job.items {
            if item.format == job.target {
                summary.count(ItemStatus::Skipped);
                events(JobEvent::ItemFinished {
                    source_id: item.source_id,
                    status: ItemStatus::Skipped,
                    outputs: Vec::new(),
                    error: None,
                    notices: Vec::new(),
                });
            } else {
                runnable.push(item);
            }
        }

        let summary = Mutex::new(summary);
        self.run_items(job, control, &runnable, &reservations, &summary, &events);
        let summary = summary.into_inner().unwrap_or_else(|p| p.into_inner());

        let status = if control.job_token().is_cancelled() {
            JobStatus::Cancelled
        } else {
            JobStatus::Completed
        };
        events(JobEvent::JobFinished {
            job_id: job.id,
            status,
            summary,
            combined_output: None,
        });
        summary
    }

    /// Converts items with bounded parallelism: workers pull the next item index in list order.
    fn run_items(
        &self,
        job: &JobSpec,
        control: &JobControl,
        items: &[&JobItem],
        reservations: &Mutex<NameReservations>,
        summary: &Mutex<JobSummary>,
        events: &EventSink,
    ) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let workers = self.parallelism.min(items.len()).max(1);
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(item) = items.get(i) else { break };
                    let status = self.run_item(job, control, item, reservations, events);
                    summary
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .count(status);
                });
            }
        });
    }

    fn run_item(
        &self,
        job: &JobSpec,
        control: &JobControl,
        item: &JobItem,
        reservations: &Mutex<NameReservations>,
        events: &EventSink,
    ) -> ItemStatus {
        let token = control.item_token(item.source_id);
        let finish = |status: ItemStatus,
                      outputs: Vec<OutputFile>,
                      error: Option<ConversionError>,
                      notices: Vec<NoticeKind>| {
            events(JobEvent::ItemFinished {
                source_id: item.source_id,
                status,
                outputs,
                error,
                notices,
            });
            status
        };

        if token.is_cancelled() {
            return finish(ItemStatus::Cancelled, Vec::new(), None, Vec::new());
        }
        let Some(converter) = self.registry.converter(item.format, job.target) else {
            let err = ConversionError::for_path(ErrorKind::Unsupported, &item.path).with_detail(
                format!("no converter for {:?} → {:?}", item.format, job.target),
            );
            return finish(ItemStatus::Failed, Vec::new(), Some(err), Vec::new());
        };

        events(JobEvent::ItemStarted {
            source_id: item.source_id,
        });
        let progress_events = events.clone();
        let source_id = item.source_id;
        let mut ctx = ConvertCtx::new(token.clone())
            .with_journal(self.journal.clone())
            .with_progress(move |p| {
                progress_events(JobEvent::ItemProgress {
                    source_id,
                    progress: p,
                });
            });

        let result = catch_unwind(AssertUnwindSafe(|| {
            converter.convert(&item.path, &job.options, &mut ctx)
        }))
        .unwrap_or_else(|panic| {
            let msg = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".to_owned());
            Err(ConversionError::for_path(ErrorKind::Internal, &item.path)
                .with_detail(format!("converter panicked: {msg}")))
        });
        let notices = ctx.take_notices();

        match result {
            Ok(staged) if !token.is_cancelled() => {
                match commit_all(staged, reservations, item.source_id) {
                    Ok(outputs) => finish(ItemStatus::Done, outputs, None, notices),
                    Err(err) => finish(ItemStatus::Failed, Vec::new(), Some(err), notices),
                }
            }
            // Cancelled after converting: discard staged outputs (dropping deletes them).
            Ok(_) => finish(ItemStatus::Cancelled, Vec::new(), None, notices),
            Err(e) if e.is_cancelled() || token.is_cancelled() => {
                finish(ItemStatus::Cancelled, Vec::new(), None, notices)
            }
            Err(e) => finish(ItemStatus::Failed, Vec::new(), Some(e), notices),
        }
    }
}

/// Commits all staged outputs of one item. If any commit fails, already committed files of this
/// item are kept (they are complete and valid) and the error is reported.
fn commit_all(
    staged: Vec<StagedOutput>,
    reservations: &Mutex<NameReservations>,
    source_id: SourceId,
) -> Result<Vec<OutputFile>, ConversionError> {
    let mut reserved = reservations.lock().unwrap_or_else(|p| p.into_inner());
    let mut out = Vec::with_capacity(staged.len());
    for s in staged {
        out.push(s.commit(&mut reserved, vec![source_id])?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_serialize_per_contract() {
        let e = JobEvent::ItemFinished {
            source_id: 3,
            status: ItemStatus::Done,
            outputs: vec![OutputFile {
                path: PathBuf::from("/x/a.jpg"),
                format: Format::Jpeg,
                source_ids: vec![3],
                page: None,
            }],
            error: None,
            notices: vec![NoticeKind::TransparencyFlattened],
        };
        let v = serde_json::to_value(&e).expect("serialize");
        assert_eq!(v["type"], "itemFinished");
        assert_eq!(v["sourceId"], 3);
        assert_eq!(v["status"], "done");
        assert_eq!(v["outputs"][0]["format"], "jpg");
        assert_eq!(v["outputs"][0]["sourceIds"][0], 3);
        assert_eq!(v["notices"][0], "transparencyFlattened");
        let f = JobEvent::JobFinished {
            job_id: 1,
            status: JobStatus::Cancelled,
            summary: JobSummary {
                succeeded: 1,
                failed: 0,
                skipped: 2,
                cancelled: 3,
            },
            combined_output: None,
        };
        let v = serde_json::to_value(&f).expect("serialize");
        assert_eq!(v["type"], "jobFinished");
        assert_eq!(v["jobId"], 1);
        assert_eq!(v["summary"]["skipped"], 2);
    }
}
