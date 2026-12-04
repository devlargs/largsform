//! Output safety (Constitution IV, FR-018, FR-020; research R14).
//!
//! Each output is first written to a hidden staging file **in the destination folder**
//! (Constitution v1.0.1, Principle I exception), then atomically moved to its final name with a
//! no-clobber rename. Existing files are never overwritten: on a name collision the next
//! `name (n).ext` is tried. Dropping an uncommitted [`StagedOutput`] deletes its staging file.
//! A [`StagingJournal`] records staging paths so leftovers from a crash can be removed at the
//! next launch or on exit.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tempfile::NamedTempFile;

use crate::error::{ConversionError, Result};
use crate::format::Format;

/// Prefix shared by every staging file. Cleanup only ever deletes files with this prefix.
pub const STAGING_PREFIX: &str = ".largsform-";

/// Identifier of a source file within a session.
pub type SourceId = u64;

/// A file the app produced (data-model `OutputFile`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputFile {
    pub path: PathBuf,
    pub format: Format,
    pub source_ids: Vec<SourceId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
}

// ---------------------------------------------------------------------------------------------
// Staging journal
// ---------------------------------------------------------------------------------------------

/// An append-only list of in-flight staging file paths, kept in the app data folder.
/// Holds paths only: never file contents or settings.
#[derive(Debug)]
pub struct StagingJournal {
    path: PathBuf,
    lock: Mutex<()>,
}

impl StagingJournal {
    /// Opens (or creates on first use) the journal at `path`.
    pub fn open(path: impl Into<PathBuf>) -> std::io::Result<Arc<Self>> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(Arc::new(Self {
            path,
            lock: Mutex::new(()),
        }))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Records a staging file before it is used.
    pub fn add(&self, staging: &Path) -> std::io::Result<()> {
        let _g = self.guard();
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(f, "{}", staging.display())?;
        f.sync_data()
    }

    /// Forgets a staging file once it was committed or deleted.
    pub fn remove(&self, staging: &Path) -> std::io::Result<()> {
        let _g = self.guard();
        let entries = self.read_entries()?;
        let target = staging.display().to_string();
        let kept: Vec<&String> = entries.iter().filter(|e| **e != target).collect();
        if kept.len() == entries.len() {
            return Ok(());
        }
        let mut f = File::create(&self.path)?;
        for e in kept {
            writeln!(f, "{e}")?;
        }
        f.sync_data()
    }

    /// Paths currently recorded.
    pub fn entries(&self) -> std::io::Result<Vec<PathBuf>> {
        let _g = self.guard();
        Ok(self
            .read_entries()?
            .into_iter()
            .map(PathBuf::from)
            .collect())
    }

    fn read_entries(&self) -> std::io::Result<Vec<String>> {
        match File::open(&self.path) {
            Ok(f) => BufReader::new(f)
                .lines()
                .filter(|l| l.as_ref().map_or(true, |s| !s.trim().is_empty()))
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Deletes every recorded staging file that still exists (only files whose name starts with
    /// [`STAGING_PREFIX`]) and clears the journal. Returns how many files were removed.
    /// Called at launch and on exit (Constitution I).
    pub fn cleanup_all(&self) -> std::io::Result<usize> {
        let _g = self.guard();
        let mut removed = 0;
        for entry in self.read_entries()? {
            let p = PathBuf::from(entry);
            let is_staging = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(STAGING_PREFIX));
            if is_staging && p.is_file() && std::fs::remove_file(&p).is_ok() {
                removed += 1;
            }
        }
        File::create(&self.path)?.sync_data()?;
        Ok(removed)
    }
}

// ---------------------------------------------------------------------------------------------
// Name reservations
// ---------------------------------------------------------------------------------------------

/// Final names claimed during one job, so outputs in a batch never collide with each other.
/// Compared case-insensitively: we must not assume the filesystem is case-sensitive.
#[derive(Debug, Default)]
pub struct NameReservations {
    taken: HashSet<PathBuf>,
}

impl NameReservations {
    pub fn new() -> Self {
        Self::default()
    }

    fn key(path: &Path) -> PathBuf {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    }

    pub fn is_reserved(&self, path: &Path) -> bool {
        self.taken.contains(&Self::key(path))
    }

    pub fn reserve(&mut self, path: &Path) {
        self.taken.insert(Self::key(path));
    }
}

/// The output file name for attempt `n` (0 = no suffix): `stem[-page-P][ (n)].ext`.
pub fn candidate_name(stem: &str, page: Option<u32>, ext: &str, n: u32) -> String {
    let base = match page {
        Some(p) => format!("{stem}-page-{p}"),
        None => stem.to_owned(),
    };
    if n == 0 {
        format!("{base}.{ext}")
    } else {
        format!("{base} ({n}).{ext}")
    }
}

// ---------------------------------------------------------------------------------------------
// Staged output
// ---------------------------------------------------------------------------------------------

/// A finished output that is not visible yet. Commit it to give it its final name; drop it to
/// delete it.
#[derive(Debug)]
pub struct StagedOutput {
    file: Option<NamedTempFile>,
    dir: PathBuf,
    stem: String,
    page: Option<u32>,
    format: Format,
    journal: Option<Arc<StagingJournal>>,
}

impl StagedOutput {
    /// Creates a hidden staging file in `dir`.
    pub fn create(
        dir: &Path,
        stem: &str,
        page: Option<u32>,
        format: Format,
        journal: Option<Arc<StagingJournal>>,
    ) -> Result<Self> {
        let file = tempfile::Builder::new()
            .prefix(STAGING_PREFIX)
            .suffix(".tmp")
            .tempfile_in(dir)
            .map_err(|e| ConversionError::from_write_io(&e, dir))?;
        // tempfile creates files readable and writable only by the owner (0600 on Unix).
        if let Some(j) = &journal {
            j.add(file.path())
                .map_err(|e| ConversionError::from_write_io(&e, dir))?;
        }
        Ok(Self {
            file: Some(file),
            dir: dir.to_path_buf(),
            stem: stem.to_owned(),
            page,
            format,
            journal,
        })
    }

    /// Path of the staging file (for tests and diagnostics).
    pub fn staging_path(&self) -> Option<&Path> {
        self.file.as_ref().map(NamedTempFile::path)
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn page(&self) -> Option<u32> {
        self.page
    }

    pub fn write_all(&mut self, bytes: &[u8]) -> Result<()> {
        let dir = self.dir.clone();
        let f = self.file.as_mut().ok_or_else(|| {
            ConversionError::new(crate::error::ErrorKind::Internal, "output")
                .with_detail("already committed")
        })?;
        f.write_all(bytes)
            .map_err(|e| ConversionError::from_write_io(&e, &dir))
    }

    /// Flushes to disk and moves the staging file to its final, non-colliding name.
    pub fn commit(
        mut self,
        reserved: &mut NameReservations,
        source_ids: Vec<SourceId>,
    ) -> Result<OutputFile> {
        let dir = self.dir.clone();
        let mut file = self.file.take().ok_or_else(|| {
            ConversionError::new(crate::error::ErrorKind::Internal, "output")
                .with_detail("already committed")
        })?;
        file.as_file_mut()
            .sync_all()
            .map_err(|e| ConversionError::from_write_io(&e, &dir))?;
        let staging_path = file.path().to_path_buf();

        let ext = self.format.extension();
        let mut n = 0u32;
        loop {
            let target = dir.join(candidate_name(&self.stem, self.page, ext, n));
            if reserved.is_reserved(&target) || target.exists() {
                n += 1;
                continue;
            }
            match file.persist_noclobber(&target) {
                Ok(persisted) => {
                    drop(persisted);
                    set_regular_permissions(&target);
                    reserved.reserve(&target);
                    if let Some(j) = &self.journal {
                        let _ = j.remove(&staging_path);
                    }
                    return Ok(OutputFile {
                        path: target,
                        format: self.format,
                        source_ids,
                        page: self.page,
                    });
                }
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                    file = e.file;
                    n += 1;
                }
                Err(e) => {
                    let err = ConversionError::from_write_io(&e.error, &dir);
                    self.file = Some(e.file); // Drop deletes it and updates the journal.
                    return Err(err);
                }
            }
            if n > 10_000 {
                return Err(ConversionError::from_write_io(
                    &std::io::Error::from(std::io::ErrorKind::AlreadyExists),
                    &dir,
                ));
            }
        }
    }
}

impl Drop for StagedOutput {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            let path = file.path().to_path_buf();
            drop(file); // NamedTempFile deletes the staging file.
            if let Some(j) = &self.journal {
                let _ = j.remove(&path);
            }
        }
    }
}

/// Committed outputs get normal file permissions instead of the staging file's owner-only mode.
#[cfg(unix)]
fn set_regular_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644));
}

#[cfg(not(unix))]
fn set_regular_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_names() {
        assert_eq!(candidate_name("photo", None, "jpg", 0), "photo.jpg");
        assert_eq!(candidate_name("photo", None, "jpg", 2), "photo (2).jpg");
        assert_eq!(candidate_name("doc", Some(3), "png", 0), "doc-page-3.png");
        assert_eq!(
            candidate_name("doc", Some(3), "png", 1),
            "doc-page-3 (1).png"
        );
    }

    #[test]
    fn reservations_are_case_insensitive() {
        let mut r = NameReservations::new();
        r.reserve(Path::new("/x/Photo.JPG"));
        assert!(r.is_reserved(Path::new("/x/photo.jpg")));
    }
}
