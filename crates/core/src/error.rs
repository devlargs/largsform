//! User-facing conversion errors (FR-026, Constitution IV).
//!
//! Every error carries a plain-language `message` that names the file and tells the user what
//! they can do, plus optional technical `detail` that the UI shows only on request.

use std::path::Path;

use serde::Serialize;

/// The category of a conversion failure. Serialized for IPC as camelCase (contracts/ipc.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    Unsupported,
    Corrupt,
    TooLarge,
    ProtectedPdf,
    SourceMissing,
    OutputNotWritable,
    DiskFull,
    Cancelled,
    Internal,
}

/// A conversion failure with a user-facing message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct ConversionError {
    pub kind: ErrorKind,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl ConversionError {
    /// Builds an error whose message refers to `subject` (a file or folder name).
    pub fn new(kind: ErrorKind, subject: &str) -> Self {
        Self {
            kind,
            message: message_for(kind, subject),
            detail: None,
        }
    }

    /// Builds an error whose message names the file or folder at `path`.
    pub fn for_path(kind: ErrorKind, path: &Path) -> Self {
        Self::new(kind, &display_name(path))
    }

    /// Error for a cancelled conversion. The message is shown as a status, not as a failure.
    pub fn cancelled() -> Self {
        Self::new(ErrorKind::Cancelled, "")
    }

    /// Attaches technical detail (shown on request in the UI).
    #[must_use]
    pub fn with_detail(mut self, detail: impl std::fmt::Display) -> Self {
        self.detail = Some(detail.to_string());
        self
    }

    /// Maps an I/O error that happened while reading a source file.
    pub fn from_read_io(err: &std::io::Error, path: &Path) -> Self {
        use std::io::ErrorKind as Io;
        let kind = match err.kind() {
            Io::NotFound => ErrorKind::SourceMissing,
            Io::PermissionDenied => ErrorKind::SourceMissing,
            Io::UnexpectedEof | Io::InvalidData => ErrorKind::Corrupt,
            _ => ErrorKind::Internal,
        };
        Self::for_path(kind, path).with_detail(err)
    }

    /// Maps an I/O error that happened while writing into the output folder `dir`.
    pub fn from_write_io(err: &std::io::Error, dir: &Path) -> Self {
        use std::io::ErrorKind as Io;
        let kind = match err.kind() {
            Io::StorageFull | Io::QuotaExceeded | Io::FileTooLarge => ErrorKind::DiskFull,
            Io::PermissionDenied | Io::ReadOnlyFilesystem | Io::NotFound | Io::NotADirectory => {
                ErrorKind::OutputNotWritable
            }
            _ => ErrorKind::Internal,
        };
        Self::for_path(kind, dir).with_detail(err)
    }

    pub fn is_cancelled(&self) -> bool {
        self.kind == ErrorKind::Cancelled
    }
}

/// The last path component, or the full path when it has none.
pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn message_for(kind: ErrorKind, subject: &str) -> String {
    match kind {
        ErrorKind::Unsupported => format!(
            "“{subject}” isn't a supported file. Largsform can convert HEIC, WebP, AVIF, JPG, \
             PNG, TIFF, GIF, SVG and PDF files."
        ),
        ErrorKind::Corrupt => format!(
            "“{subject}” appears to be damaged or incomplete, so it couldn't be read. Try \
             exporting it again from the app that created it."
        ),
        ErrorKind::TooLarge => format!(
            "“{subject}” is too large to convert on this computer. Try a smaller version of the \
             image."
        ),
        ErrorKind::ProtectedPdf => format!(
            "“{subject}” is password-protected. Password-protected PDFs aren't supported yet."
        ),
        ErrorKind::SourceMissing => format!(
            "“{subject}” is no longer available. It may have been moved, renamed or deleted, or \
             Largsform may not have permission to read it."
        ),
        ErrorKind::OutputNotWritable => format!(
            "Largsform can't save files in “{subject}”. Choose a different output folder or \
             check the folder's permissions."
        ),
        ErrorKind::DiskFull => {
            "There isn't enough free disk space to save the converted file. Free up some space \
             and try again."
                .to_owned()
        }
        ErrorKind::Cancelled => "Conversion cancelled.".to_owned(),
        ErrorKind::Internal => format!(
            "Largsform hit an unexpected problem converting “{subject}”. Please try again. If it \
             keeps happening, please report it."
        ),
    }
}

pub type Result<T, E = ConversionError> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_name_the_file() {
        let e = ConversionError::for_path(ErrorKind::Corrupt, Path::new("/tmp/photo.heic"));
        assert!(e.message.contains("photo.heic"));
        assert!(!e.message.contains("/tmp"));
    }

    #[test]
    fn io_mapping() {
        let nf = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(
            ConversionError::from_read_io(&nf, Path::new("a.jpg")).kind,
            ErrorKind::SourceMissing
        );
        let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
        assert_eq!(
            ConversionError::from_write_io(&full, Path::new("out")).kind,
            ErrorKind::DiskFull
        );
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(
            ConversionError::from_write_io(&denied, Path::new("out")).kind,
            ErrorKind::OutputNotWritable
        );
    }

    #[test]
    fn serializes_camel_case() {
        let e = ConversionError::new(ErrorKind::ProtectedPdf, "a.pdf");
        let v = serde_json::to_value(&e).expect("serialize");
        assert_eq!(v["kind"], "protectedPdf");
        assert!(v.get("detail").is_none());
    }
}
