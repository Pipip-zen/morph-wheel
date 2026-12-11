//! Clipboard read + validate. E2-T01.
//!
//! Reads the file path(s) placed on the clipboard by Explorer's "Copy", then
//! validates that the first entry exists and is a file (not a folder).

use std::path::{Path, PathBuf};

/// Structured failures when reading a source file from the clipboard.
#[derive(Debug)]
pub enum ClipboardError {
    /// Clipboard holds no file list (empty, or copied content that is not a file).
    Empty,
    /// The file list was present but contained no usable path.
    NoFile,
    /// The clipboard path no longer exists on disk.
    NotFound(PathBuf),
    /// The clipboard path points to a directory, not a file.
    IsDirectory(PathBuf),
    /// Underlying clipboard access failed.
    Arboard(arboard::Error),
}

impl std::fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClipboardError::Empty => write!(f, "clipboard is empty or holds no file"),
            ClipboardError::NoFile => write!(f, "clipboard has no file path"),
            ClipboardError::NotFound(p) => {
                write!(f, "clipboard path does not exist: {}", p.display())
            }
            ClipboardError::IsDirectory(p) => {
                write!(f, "clipboard path is a folder, not a file: {}", p.display())
            }
            ClipboardError::Arboard(e) => write!(f, "clipboard error: {e}"),
        }
    }
}

impl std::error::Error for ClipboardError {}

impl From<arboard::Error> for ClipboardError {
    fn from(e: arboard::Error) -> Self {
        match e {
            arboard::Error::ContentNotAvailable => ClipboardError::Empty,
            other => ClipboardError::Arboard(other),
        }
    }
}

/// Validates that `path` exists and is a regular file. Pure, filesystem-only,
/// so it can be unit tested without touching the real clipboard.
pub fn validate_path(path: &Path) -> Result<PathBuf, ClipboardError> {
    if !path.exists() {
        return Err(ClipboardError::NotFound(path.to_path_buf()));
    }
    if path.is_dir() {
        return Err(ClipboardError::IsDirectory(path.to_path_buf()));
    }
    Ok(path.to_path_buf())
}

/// Reads the first file path from the clipboard and validates it.
pub fn read_clipboard_file() -> Result<PathBuf, ClipboardError> {
    let mut clipboard = arboard::Clipboard::new()?;
    let mut paths = clipboard.get().file_list()?;
    if paths.is_empty() {
        return Err(ClipboardError::NoFile);
    }
    let first = paths.remove(0);
    validate_path(&first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn missing_path_is_not_found() {
        let p = temp_path("morph_definitely_missing_abc123.tmp");
        assert!(matches!(
            validate_path(&p),
            Err(ClipboardError::NotFound(_))
        ));
    }

    #[test]
    fn directory_is_rejected() {
        let dir = std::env::temp_dir();
        assert!(matches!(
            validate_path(&dir),
            Err(ClipboardError::IsDirectory(_))
        ));
    }

    #[test]
    fn existing_file_is_accepted() {
        let p = temp_path("morph_clipboard_ok_test.tmp");
        fs::write(&p, b"x").expect("write temp file");
        let result = validate_path(&p);
        let _ = fs::remove_file(&p);
        assert_eq!(result.expect("valid file"), p);
    }

    #[test]
    fn content_not_available_maps_to_empty() {
        let e: ClipboardError = arboard::Error::ContentNotAvailable.into();
        assert!(matches!(e, ClipboardError::Empty));
    }
}
