//! Conversion dispatcher + job worker. E3-T03.
//!
//! Picks the right engine for a target, runs it with a single concurrency
//! worker, and reports status to the UI. Engines are external binaries; this
//! layer only routes and translates their results.

pub mod document;
pub mod exec;
pub mod image;
pub mod media;
pub mod output;
pub mod powerpoint;
pub mod targets;
pub mod tools;
pub mod word;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use targets::{Engine, Target};

/// Structured conversion failure.
#[derive(Debug)]
pub enum ConvertError {
    /// The engine binary needed for this target is not installed / not on PATH.
    ToolMissing {
        tool: &'static str,
        hint: &'static str,
    },
    /// The engine ran but failed (message usually carries its stderr).
    Failed {
        engine: &'static str,
        message: String,
    },
    /// This conversion pair is intentionally unsupported.
    Unsupported(String),
    /// Filesystem / process I/O error.
    Io(std::io::Error),
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConvertError::ToolMissing { tool, hint } => {
                write!(f, "{tool} not found. {hint}")
            }
            ConvertError::Failed { engine, message } => {
                write!(f, "{engine} failed: {message}")
            }
            ConvertError::Unsupported(m) => write!(f, "{m}"),
            ConvertError::Io(e) => write!(f, "I/O error: {e}"),
        }
    }
}

impl std::error::Error for ConvertError {}

/// Status streamed from the worker to the UI.
#[derive(Debug, Clone)]
pub enum JobStatus {
    /// A conversion has begun.
    Started { target: &'static str },
    /// Finished successfully; path is the written output file.
    Done { target: &'static str, path: PathBuf },
    /// Failed; message is user-showable.
    Error {
        target: &'static str,
        message: String,
    },
}

/// Detects which external engines are installed on this machine.
pub fn engine_availability() -> targets::EngineAvailability {
    targets::EngineAvailability {
        image: true,
        ffmpeg: media::available(),
        document: word::available(),
        powerpoint: powerpoint::available(),
    }
}

/// Converts `source` to `target`, choosing the engine from `target.engine`.
///
/// Document targets run through Microsoft Word, except PDF → TXT which is
/// extracted in pure Rust (Word cannot read PDFs). Presentations run through
/// PowerPoint.
pub fn convert(source: &Path, target: &Target) -> Result<PathBuf, ConvertError> {
    let source = exec::absolute(source);
    let out = output::output_path(&source, target.ext);
    let result = match target.engine {
        Engine::Image => image::convert(&source, &out),
        Engine::Ffmpeg => media::convert(&source, &out),
        Engine::Document => {
            if document::is_pdf(&source) && target.ext.eq_ignore_ascii_case("txt") {
                document::extract_pdf_text(&source, &out)
            } else if powerpoint::handles(&source) {
                powerpoint::convert(&source, &out, target.ext)
            } else {
                word::convert(&source, &out, target.ext)
            }
        }
    };
    if let Err(e) = result {
        // Engines can leave a zero-byte or partial file behind; remove it so a
        // retry reuses the clean name instead of piling up `(n)` suffixes.
        let _ = std::fs::remove_file(&out);
        return Err(e);
    }
    Ok(out)
}

/// Runs one job and reports status through `status`. Intended to be called on a
/// worker thread so the UI never blocks.
pub fn run_job(source: PathBuf, target: Target, status: Sender<JobStatus>) {
    let _ = status.send(JobStatus::Started {
        target: target.label,
    });
    match convert(&source, &target) {
        Ok(path) => {
            let _ = status.send(JobStatus::Done {
                target: target.label,
                path,
            });
        }
        Err(e) => {
            let _ = status.send(JobStatus::Error {
                target: target.label,
                message: e.to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{Category, SourceKind};

    #[test]
    fn image_target_routes_to_image_engine() {
        let kind = SourceKind {
            category: Category::Image,
            ext: Some("png".into()),
        };
        let targets = targets::targets_for(&kind);
        let jpg = targets.iter().find(|t| t.ext == "jpg").unwrap();
        assert_eq!(jpg.engine, Engine::Image);
    }

    #[test]
    fn document_targets_route_to_word_engine() {
        let kind = SourceKind {
            category: Category::Document,
            ext: Some("docx".into()),
        };
        let targets = targets::targets_for(&kind);
        let pdf = targets.iter().find(|t| t.ext == "pdf").unwrap();
        // Document conversion runs through Microsoft Word.
        assert_eq!(pdf.engine, Engine::Document);
    }

    #[test]
    fn error_display_is_readable() {
        let e = ConvertError::ToolMissing {
            tool: "FFmpeg",
            hint: "install it",
        };
        assert!(e.to_string().contains("FFmpeg"));
        assert!(e.to_string().contains("install it"));
    }
}
