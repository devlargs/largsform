//! Shared application state.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use largsform_core::format::SourceInfo;
use largsform_core::job::{JobControl, JobId, JobRunner};
use largsform_core::output::{SourceId, StagingJournal};
use largsform_core::registry::Registry;
use serde::Serialize;

/// A file in the user's list (contracts/ipc.md `SourceFile`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFile {
    pub id: SourceId,
    pub path: PathBuf,
    pub name: String,
    #[serde(flatten)]
    pub info: SourceInfo,
}

pub struct AppState {
    pub registry: Arc<Registry>,
    pub journal: Option<Arc<StagingJournal>>,
    pub sources: Mutex<BTreeMap<SourceId, SourceFile>>,
    pub jobs: Mutex<HashMap<JobId, JobControl>>,
    /// Outputs produced in this session: the only paths `open_output`/`reveal_output` accept.
    pub outputs: Mutex<HashSet<PathBuf>>,
    pub running_jobs: Arc<AtomicUsize>,
    next_source: AtomicU64,
    next_job: AtomicU64,
}

impl AppState {
    pub fn new(registry: Arc<Registry>, journal: Option<Arc<StagingJournal>>) -> Self {
        Self {
            registry,
            journal,
            sources: Mutex::new(BTreeMap::new()),
            jobs: Mutex::new(HashMap::new()),
            outputs: Mutex::new(HashSet::new()),
            running_jobs: Arc::new(AtomicUsize::new(0)),
            next_source: AtomicU64::new(1),
            next_job: AtomicU64::new(1),
        }
    }

    pub fn runner(&self) -> JobRunner {
        JobRunner::new(self.registry.clone(), self.journal.clone())
    }

    pub fn next_source_id(&self) -> SourceId {
        self.next_source.fetch_add(1, Ordering::SeqCst)
    }

    pub fn next_job_id(&self) -> JobId {
        self.next_job.fetch_add(1, Ordering::SeqCst)
    }

    /// Cancels every running job (used on exit).
    pub fn cancel_all(&self) {
        for control in lock(&self.jobs).values() {
            control.cancel_job();
        }
    }
}

/// Locks a mutex, recovering from poisoning (a panicking worker must not wedge the app).
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
