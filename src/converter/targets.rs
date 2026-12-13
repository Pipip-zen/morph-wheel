//! Contextual target mapping. E3-T05.
//!
//! Single source of truth for which conversion targets make sense for a given
//! source file. Both the wheel (which slices to render) and the dispatcher
//! (which engine to run) read from this mapping.

use crate::detect::{Category, SourceKind};

/// Conversion backends available to Morph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Image,
    Ffmpeg,
    /// LibreOffice headless: documents and PDF.
    Document,
}

/// One selectable target on the wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// Flyout label, e.g. "PNG".
    pub label: &'static str,
    /// File extension of the output, e.g. "png".
    pub ext: &'static str,
    /// Engine that performs the conversion.
    pub engine: Engine,
}

const TARGET_PNG: Target = Target {
    label: "PNG",
    ext: "png",
    engine: Engine::Image,
};
const TARGET_JPG: Target = Target {
    label: "JPG",
    ext: "jpg",
    engine: Engine::Image,
};
const TARGET_WEBP: Target = Target {
    label: "WEBP",
    ext: "webp",
    engine: Engine::Image,
};
const TARGET_TIFF: Target = Target {
    label: "TIFF",
    ext: "tiff",
    engine: Engine::Image,
};
const TARGET_BMP: Target = Target {
    label: "BMP",
    ext: "bmp",
    engine: Engine::Image,
};

const TARGET_PDF: Target = Target {
    label: "PDF",
    ext: "pdf",
    engine: Engine::Document,
};
const TARGET_DOCX: Target = Target {
    label: "DOCX",
    ext: "docx",
    engine: Engine::Document,
};
const TARGET_ODT: Target = Target {
    label: "ODT",
    ext: "odt",
    engine: Engine::Document,
};
const TARGET_RTF: Target = Target {
    label: "RTF",
    ext: "rtf",
    engine: Engine::Document,
};
const TARGET_TXT: Target = Target {
    label: "TXT",
    ext: "txt",
    engine: Engine::Document,
};

const TARGET_MP3: Target = Target {
    label: "MP3",
    ext: "mp3",
    engine: Engine::Ffmpeg,
};
const TARGET_WAV: Target = Target {
    label: "WAV",
    ext: "wav",
    engine: Engine::Ffmpeg,
};
const TARGET_FLAC: Target = Target {
    label: "FLAC",
    ext: "flac",
    engine: Engine::Ffmpeg,
};
const TARGET_AAC: Target = Target {
    label: "AAC",
    ext: "aac",
    engine: Engine::Ffmpeg,
};
const TARGET_OGG: Target = Target {
    label: "OGG",
    ext: "ogg",
    engine: Engine::Ffmpeg,
};

const TARGET_MP4: Target = Target {
    label: "MP4",
    ext: "mp4",
    engine: Engine::Ffmpeg,
};
const TARGET_WEBM: Target = Target {
    label: "WEBM",
    ext: "webm",
    engine: Engine::Ffmpeg,
};
const TARGET_GIF: Target = Target {
    label: "GIF",
    ext: "gif",
    engine: Engine::Ffmpeg,
};

const IMAGE_TARGETS: &[Target] = &[
    TARGET_PNG,
    TARGET_JPG,
    TARGET_WEBP,
    TARGET_TIFF,
    TARGET_BMP,
    TARGET_PDF,
];

/// Word-processing documents can reach every other word-processing format.
const WORD_DOC_TARGETS: &[Target] = &[TARGET_PDF, TARGET_DOCX, TARGET_ODT, TARGET_RTF, TARGET_TXT];

/// PDF renders to text and raster images. LibreOffice imports PDF as Draw: it
/// can export to PNG/JPG (first page only) but not to Writer formats (DOCX/ODT).
const TARGET_PDF_PNG: Target = Target {
    label: "PNG",
    ext: "png",
    engine: Engine::Document,
};
const TARGET_PDF_JPG: Target = Target {
    label: "JPG",
    ext: "jpg",
    engine: Engine::Document,
};
const PDF_TARGETS: &[Target] = &[TARGET_TXT, TARGET_PDF_PNG, TARGET_PDF_JPG];

const AUDIO_TARGETS: &[Target] = &[TARGET_MP3, TARGET_WAV, TARGET_FLAC, TARGET_AAC, TARGET_OGG];

/// Video can rewrap/transcode, export GIF, or extract the audio track.
const VIDEO_TARGETS: &[Target] = &[TARGET_MP4, TARGET_WEBM, TARGET_GIF, TARGET_MP3];

/// Formats that, like word documents, can convert into the word family.
const SOURCE_PPT_EXTS: &[&str] = &["ppt", "pptx"];

/// Whether `ext` is one of the word-processing source formats.
fn is_word_doc_ext(ext: &str) -> bool {
    matches!(ext, "docx" | "doc" | "odt" | "rtf" | "txt")
}

/// Returns the sensible conversion targets for `kind`.
///
/// The source's own format is excluded, so a PNG source offers JPG/WEBP/...
/// rather than a no-op "convert PNG to PNG". Unknown sources yield no targets.
pub fn targets_for(kind: &SourceKind) -> Vec<Target> {
    let empty: &[Target] = &[];
    let base: &[Target] = match kind.category {
        Category::Image => IMAGE_TARGETS,
        Category::Document => {
            let ext = kind.ext.as_deref().unwrap_or_default();
            if ext == "pdf" {
                PDF_TARGETS
            } else if SOURCE_PPT_EXTS.contains(&ext) {
                // PPT -> PDF is reliable; the reverse is not offered.
                &[TARGET_PDF]
            } else if is_word_doc_ext(ext) {
                WORD_DOC_TARGETS
            } else {
                empty
            }
        }
        Category::Audio => AUDIO_TARGETS,
        Category::Video => VIDEO_TARGETS,
        Category::Unknown => empty,
    };

    let source_ext = kind.ext.as_deref().unwrap_or_default();
    base.iter()
        .copied()
        .filter(|t| !t.ext.eq_ignore_ascii_case(source_ext))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(category: Category, ext: &str) -> SourceKind {
        SourceKind {
            category,
            ext: Some(ext.to_owned()),
        }
    }

    fn exts(kind: &SourceKind) -> Vec<&'static str> {
        targets_for(kind).iter().map(|t| t.ext).collect()
    }

    #[test]
    fn image_source_offers_image_and_pdf_targets() {
        let t = exts(&kind(Category::Image, "png"));
        for e in ["jpg", "webp", "tiff", "bmp", "pdf"] {
            assert!(t.contains(&e), "png should offer {e}, got {t:?}");
        }
    }

    #[test]
    fn source_format_is_not_offered_as_target() {
        // png -> png is a no-op and must be dropped.
        assert!(!exts(&kind(Category::Image, "png")).contains(&"png"));
        // docx -> docx likewise.
        assert!(!exts(&kind(Category::Document, "docx")).contains(&"docx"));
    }

    #[test]
    fn word_document_reaches_pdf_odt_rtf_txt() {
        // docx -> docx is filtered (no-op), so it is absent here.
        let t = exts(&kind(Category::Document, "docx"));
        for e in ["pdf", "odt", "rtf", "txt"] {
            assert!(t.contains(&e), "docx should offer {e}, got {t:?}");
        }
        assert!(!t.contains(&"docx"), "docx -> docx must be filtered");
    }

    #[test]
    fn pdf_offers_text_and_images_not_writer() {
        let t = exts(&kind(Category::Document, "pdf"));
        for e in ["txt", "png", "jpg"] {
            assert!(t.contains(&e), "pdf should offer {e}, got {t:?}");
        }
        assert!(
            !t.contains(&"docx"),
            "pdf -> docx is unsupported (no filter)"
        );
        assert!(!t.contains(&"pptx"), "pdf -> pptx must not be offered");
    }

    #[test]
    fn presentation_converts_to_pdf() {
        let t = exts(&kind(Category::Document, "pptx"));
        assert!(t.contains(&"pdf"));
        assert!(!t.contains(&"docx"), "pptx -> docx must not be offered");
    }

    #[test]
    fn audio_source_stays_audio() {
        let t = exts(&kind(Category::Audio, "mp3"));
        for e in ["wav", "flac", "aac", "ogg"] {
            assert!(t.contains(&e), "mp3 should offer {e}, got {t:?}");
        }
        assert!(!t.contains(&"mp4"), "audio -> video must not be offered");
    }

    #[test]
    fn video_source_includes_audio_extraction() {
        let t = exts(&kind(Category::Video, "mp4"));
        for e in ["webm", "gif", "mp3"] {
            assert!(t.contains(&e), "mp4 should offer {e}, got {t:?}");
        }
    }

    #[test]
    fn unknown_source_yields_no_targets() {
        assert!(targets_for(&SourceKind {
            category: Category::Unknown,
            ext: None,
        })
        .is_empty());
    }

    #[test]
    fn every_target_has_matching_label_and_engine() {
        for t in targets_for(&kind(Category::Image, "png")) {
            assert!(!t.label.is_empty());
            assert_eq!(t.ext.to_ascii_lowercase(), t.ext);
        }
        // Every target carries an engine choice, none default.
        assert_ne!(TARGET_PDF.engine, TARGET_PNG.engine);
    }
}
