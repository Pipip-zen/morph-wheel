//! Contextual target mapping. E3-T05.
//!
//! Single source of truth for which conversion targets make sense for a given
//! source file. Both the wheel (which slices to render) and the dispatcher
//! (which engine to run) read from this mapping. The user can override each
//! category's list through `config.ron`.

use crate::detect::{Category, SourceKind};

/// Conversion backends available to Morph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Image,
    Ffmpeg,
    /// Microsoft Office (Word/PowerPoint) or pure-Rust PDF text.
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

/// Target format lists per source category, loaded from config.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SliceConfig {
    pub image: Vec<String>,
    pub document: Vec<String>,
    pub pdf: Vec<String>,
    pub presentation: Vec<String>,
    pub audio: Vec<String>,
    pub video: Vec<String>,
}

impl Default for SliceConfig {
    fn default() -> Self {
        Self {
            image: strings(&["png", "jpg", "webp", "tiff", "bmp"]),
            document: strings(&["pdf", "docx", "odt", "rtf", "txt"]),
            // Word cannot read PDFs, so the only PDF target is text, extracted in
            // pure Rust. Rasterising a PDF page is no longer offered.
            pdf: strings(&["txt"]),
            // Presentations convert to PDF via Microsoft PowerPoint.
            presentation: strings(&["pdf"]),
            audio: strings(&["mp3", "wav", "flac", "aac", "ogg"]),
            video: strings(&["mp4", "webm", "gif", "mp3"]),
        }
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// Canonical target for an output extension, or `None` when unsupported.
pub fn target_for_ext(ext: &str) -> Option<Target> {
    let ext = ext.to_ascii_lowercase();
    let engine = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "tiff" | "bmp" => Engine::Image,
        "pdf" | "docx" | "doc" | "odt" | "rtf" | "txt" | "pptx" | "ppt" => Engine::Document,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "mp4" | "webm" | "gif" => Engine::Ffmpeg,
        _ => return None,
    };
    let label: &'static str = match ext.as_str() {
        "png" => "PNG",
        "jpg" | "jpeg" => "JPG",
        "webp" => "WEBP",
        "tiff" => "TIFF",
        "bmp" => "BMP",
        "pdf" => "PDF",
        "docx" => "DOCX",
        "doc" => "DOC",
        "odt" => "ODT",
        "rtf" => "RTF",
        "txt" => "TXT",
        "pptx" => "PPTX",
        "ppt" => "PPT",
        "mp3" => "MP3",
        "wav" => "WAV",
        "flac" => "FLAC",
        "aac" => "AAC",
        "ogg" => "OGG",
        "mp4" => "MP4",
        "webm" => "WEBM",
        "gif" => "GIF",
        _ => return None,
    };
    let ext: &'static str = match ext.as_str() {
        "jpeg" => "jpg",
        "png" => "png",
        "jpg" => "jpg",
        "webp" => "webp",
        "tiff" => "tiff",
        "bmp" => "bmp",
        "pdf" => "pdf",
        "docx" => "docx",
        "doc" => "doc",
        "odt" => "odt",
        "rtf" => "rtf",
        "txt" => "txt",
        "pptx" => "pptx",
        "ppt" => "ppt",
        "mp3" => "mp3",
        "wav" => "wav",
        "flac" => "flac",
        "aac" => "aac",
        "ogg" => "ogg",
        "mp4" => "mp4",
        "webm" => "webm",
        "gif" => "gif",
        _ => return None,
    };
    Some(Target { label, ext, engine })
}

const SOURCE_PPT_EXTS: &[&str] = &["ppt", "pptx"];

/// Whether the source is a presentation (PowerPoint), which Word cannot open.
pub fn is_presentation(kind: &SourceKind) -> bool {
    kind.category == Category::Document
        && kind
            .ext
            .as_deref()
            .map(|e| SOURCE_PPT_EXTS.contains(&e.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
}

/// Whether the clipboard source is a PDF.
fn is_pdf_source(kind: &SourceKind) -> bool {
    kind.ext
        .as_deref()
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Target extensions configured for `kind`.
fn configured_exts<'a>(kind: &SourceKind, slices: &'a SliceConfig) -> &'a [String] {
    match kind.category {
        Category::Image => &slices.image,
        Category::Audio => &slices.audio,
        Category::Video => &slices.video,
        Category::Unknown => &[],
        Category::Document => {
            let ext = kind.ext.as_deref().unwrap_or_default();
            if ext == "pdf" {
                &slices.pdf
            } else if SOURCE_PPT_EXTS.contains(&ext) {
                &slices.presentation
            } else {
                &slices.document
            }
        }
    }
}

/// Returns the sensible conversion targets for `kind` using `slices`.
///
/// The source's own format is excluded, so a PNG source offers JPG/WEBP/...
/// rather than a no-op "convert PNG to PNG". Unknown sources yield no targets.
pub fn targets_for_with(kind: &SourceKind, slices: &SliceConfig) -> Vec<Target> {
    let source_ext = kind.ext.as_deref().unwrap_or_default();
    let mut out: Vec<Target> = Vec::new();
    for ext in configured_exts(kind, slices) {
        let Some(target) = target_for_ext(ext) else {
            continue;
        };
        // Word cannot turn a raster image into a PDF, so drop that target even
        // if a stale config still lists it under `image`.
        if target.ext.eq_ignore_ascii_case("pdf") && kind.category == Category::Image {
            continue;
        }
        if target.ext.eq_ignore_ascii_case(source_ext) {
            continue;
        }
        if !out.iter().any(|t| t.ext == target.ext) {
            out.push(target);
        }
    }
    out
}

/// Which external engines are currently installed. The image engine is pure
/// Rust and always available; the others depend on the user's machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineAvailability {
    pub image: bool,
    pub ffmpeg: bool,
    pub document: bool,
    pub powerpoint: bool,
}

impl EngineAvailability {
    /// Everything available (used by tests and as a permissive default).
    pub fn all() -> Self {
        Self {
            image: true,
            ffmpeg: true,
            document: true,
            powerpoint: true,
        }
    }

    /// Whether `engine` can run.
    pub fn has(&self, engine: Engine) -> bool {
        match engine {
            Engine::Image => self.image,
            Engine::Ffmpeg => self.ffmpeg,
            Engine::Document => self.document,
        }
    }
}

impl Default for EngineAvailability {
    fn default() -> Self {
        Self::all()
    }
}

/// PDF → TXT is extracted in pure Rust, so it never needs Microsoft Word even
/// though its target carries the `Document` engine.
fn is_pdf_text_extraction(kind: &SourceKind, target: &Target) -> bool {
    target.ext.eq_ignore_ascii_case("txt") && is_pdf_source(kind)
}

/// Drops targets whose engine is missing on this machine, keeping the wheel to
/// conversions that can actually run. PDF → TXT stays because it is pure Rust.
pub fn retain_available(
    kind: &SourceKind,
    targets: Vec<Target>,
    avail: EngineAvailability,
) -> Vec<Target> {
    targets
        .into_iter()
        .filter(|t| {
            if is_pdf_text_extraction(kind, t) {
                return true;
            }
            if is_presentation(kind) {
                return avail.powerpoint;
            }
            avail.has(t.engine)
        })
        .collect()
}

/// Returns targets using the default (built-in) slice lists.
#[allow(dead_code)] // public helper for examples/tests; the app passes config
pub fn targets_for(kind: &SourceKind) -> Vec<Target> {
    targets_for_with(kind, &SliceConfig::default())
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
    fn image_source_offers_raster_targets() {
        let t = exts(&kind(Category::Image, "png"));
        for e in ["jpg", "webp", "tiff", "bmp"] {
            assert!(t.contains(&e), "png should offer {e}, got {t:?}");
        }
        assert!(!t.contains(&"pdf"), "Word-only mode does not do image->pdf");
    }

    #[test]
    fn source_format_is_not_offered_as_target() {
        assert!(!exts(&kind(Category::Image, "png")).contains(&"png"));
        assert!(!exts(&kind(Category::Document, "docx")).contains(&"docx"));
    }

    #[test]
    fn word_document_reaches_pdf_odt_rtf_txt() {
        let t = exts(&kind(Category::Document, "docx"));
        for e in ["pdf", "odt", "rtf", "txt"] {
            assert!(t.contains(&e), "docx should offer {e}, got {t:?}");
        }
        assert!(!t.contains(&"docx"), "docx -> docx must be filtered");
    }

    #[test]
    fn pdf_offers_text_only() {
        let t = exts(&kind(Category::Document, "pdf"));
        assert_eq!(t, vec!["txt"], "pdf should offer only txt, got {t:?}");
    }

    #[test]
    fn presentation_offers_pdf() {
        let t = exts(&kind(Category::Document, "pptx"));
        assert_eq!(t, vec!["pdf"], "pptx should offer pdf, got {t:?}");
    }

    #[test]
    fn presentation_needs_powerpoint_not_word() {
        let k = kind(Category::Document, "pptx");
        let all = targets_for_with(&k, &SliceConfig::default());
        let without_ppt = EngineAvailability {
            image: true,
            ffmpeg: true,
            document: true,
            powerpoint: false,
        };
        assert!(retain_available(&k, all.clone(), without_ppt).is_empty());

        let with_ppt = EngineAvailability {
            powerpoint: true,
            ..without_ppt
        };
        let kept = retain_available(&k, all, with_ppt);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].ext, "pdf");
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
    fn config_override_changes_wheel_targets() {
        let slices = SliceConfig {
            image: strings(&["webp"]),
            ..SliceConfig::default()
        };
        let t: Vec<&str> = targets_for_with(&kind(Category::Image, "png"), &slices)
            .iter()
            .map(|t| t.ext)
            .collect();
        assert_eq!(t, vec!["webp"]);
    }

    #[test]
    fn config_override_keeps_engine_mapping() {
        let slices = SliceConfig {
            document: strings(&["pdf"]),
            ..SliceConfig::default()
        };
        let t = targets_for_with(&kind(Category::Document, "docx"), &slices);
        assert_eq!(t[0].engine, Engine::Document);
    }

    #[test]
    fn target_for_ext_maps_engines() {
        assert_eq!(target_for_ext("png").unwrap().engine, Engine::Image);
        assert_eq!(target_for_ext("PDF").unwrap().engine, Engine::Document);
        assert_eq!(target_for_ext("mp3").unwrap().engine, Engine::Ffmpeg);
        assert_eq!(target_for_ext("jpeg").unwrap().ext, "jpg");
        assert!(target_for_ext("zzz").is_none());
    }

    #[test]
    fn retain_available_drops_ffmpeg_targets_when_missing() {
        let k = kind(Category::Audio, "mp3");
        let all = targets_for_with(&k, &SliceConfig::default());
        let avail = EngineAvailability {
            image: true,
            ffmpeg: false,
            document: true,
            powerpoint: true,
        };
        assert!(retain_available(&k, all, avail).is_empty());
    }

    #[test]
    fn retain_available_keeps_pure_image_targets() {
        let k = kind(Category::Image, "png");
        let all = targets_for_with(&k, &SliceConfig::default());
        let avail = EngineAvailability {
            image: true,
            ffmpeg: false,
            document: false,
            powerpoint: false,
        };
        let kept = retain_available(&k, all, avail);
        assert!(kept.iter().all(|t| t.engine == Engine::Image));
        assert!(kept.iter().any(|t| t.ext == "jpg"));
        assert!(
            !kept.iter().any(|t| t.ext == "pdf"),
            "image->pdf is not offered in Word-only mode"
        );
    }

    #[test]
    fn pdf_text_extraction_survives_without_word() {
        let k = kind(Category::Document, "pdf");
        let all = targets_for_with(&k, &SliceConfig::default());
        let avail = EngineAvailability {
            image: true,
            ffmpeg: true,
            document: false,
            powerpoint: false,
        };
        let exts: Vec<&str> = retain_available(&k, all, avail)
            .iter()
            .map(|t| t.ext)
            .collect();
        assert_eq!(exts, vec!["txt"], "pdf->txt is pure Rust, got {exts:?}");
    }

    #[test]
    fn retain_available_keeps_all_when_tools_present() {
        let k = kind(Category::Document, "docx");
        let all = targets_for_with(&k, &SliceConfig::default());
        let n = all.len();
        assert_eq!(
            retain_available(&k, all, EngineAvailability::all()).len(),
            n
        );
    }

    #[test]
    fn every_default_target_is_resolvable() {
        let slices = SliceConfig::default();
        for list in [
            &slices.image,
            &slices.document,
            &slices.pdf,
            &slices.presentation,
            &slices.audio,
            &slices.video,
        ] {
            for ext in list {
                assert!(target_for_ext(ext).is_some(), "unresolvable {ext}");
            }
        }
    }
}
