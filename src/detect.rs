//! Magic bytes category detection. E2-T02 (base) + E2-T05 (documents).
//!
//! Detection is based on file contents (magic bytes), never the extension,
//! except for text-based document formats (rtf/txt) that have no reliable
//! signature; those fall back to the extension.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Coarse media category that drives which wheel targets are offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Image,
    Document,
    Audio,
    Video,
    /// Content not recognized as any supported media/document.
    Unknown,
}

/// A detected source file: its category plus the concrete format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceKind {
    pub category: Category,
    /// Normalized extension, lowercase, no dot (e.g. "png", "docx", "pdf").
    pub ext: Option<String>,
}

/// Document extensions that may present as a generic container (ZIP/OLE) to
/// magic-byte detection. `docx`/`pptx`/`xlsx` are ZIP; `doc`/`ppt`/`xls` are
/// OLE compound files. When `infer` only sees the container, we trust the
/// extension. `rtf`/`txt` simply have no signature at all.
const DOCUMENT_EXTS: &[&str] = &[
    "docx", "doc", "odt", "rtf", "txt", "pptx", "ppt", "xlsx", "xls",
];

/// Maps an `infer` matcher type to our coarse category.
fn category_of(matcher: infer::MatcherType) -> Category {
    match matcher {
        infer::MatcherType::Image => Category::Image,
        infer::MatcherType::Doc => Category::Document,
        infer::MatcherType::Audio => Category::Audio,
        infer::MatcherType::Video => Category::Video,
        _ => Category::Unknown,
    }
}

/// Classifies an in-memory buffer into category + concrete format.
pub fn detect_kind(bytes: &[u8]) -> SourceKind {
    match infer::get(bytes) {
        Some(t) => {
            let ext = t.extension().to_owned();
            // `infer` files PDF under `Archive`; treat it as a document.
            let category = if ext == "pdf" {
                Category::Document
            } else {
                category_of(t.matcher_type())
            };
            SourceKind {
                category,
                ext: Some(ext),
            }
        }
        None => SourceKind {
            category: Category::Unknown,
            ext: None,
        },
    }
}

/// Reads the head of `path` and classifies it. The file name is used only as a
/// fallback for text-based documents; everything else is decided by content.
pub fn detect_file(path: &Path) -> io::Result<SourceKind> {
    let mut file = File::open(path)?;
    let mut head = [0u8; 8192];
    let n = file.read(&mut head)?;
    let mut kind = detect_kind(&head[..n]);

    if kind.category == Category::Unknown {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext = ext.to_ascii_lowercase();
            if DOCUMENT_EXTS.contains(&ext.as_str()) {
                kind = SourceKind {
                    category: Category::Document,
                    ext: Some(ext),
                };
            }
        }
    }

    Ok(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    const WAV: &[u8] = b"RIFF\x24\x00\x00\x00WAVEfmt ";
    const MP4: &[u8] = &[
        0x00, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0, 0, 0, 0,
    ];
    const PDF: &[u8] = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n";

    /// Minimal zip local header whose stored filename makes `infer` classify
    /// it as OOXML docx/pptx. Offset 0x1E is where the filename begins.
    fn ooxml_head(name: &str) -> Vec<u8> {
        let mut v = vec![b'P', b'K', 0x03, 0x04];
        v.resize(0x1E, 0);
        v.extend_from_slice(name.as_bytes());
        v
    }

    #[test]
    fn detects_image_audio_video_with_ext() {
        assert_eq!(
            detect_kind(PNG),
            SourceKind {
                category: Category::Image,
                ext: Some("png".into())
            }
        );
        assert_eq!(detect_kind(WAV).category, Category::Audio);
        assert_eq!(detect_kind(MP4).category, Category::Video);
    }

    #[test]
    fn detects_pdf_as_document() {
        let kind = detect_kind(PDF);
        assert_eq!(kind.category, Category::Document);
        assert_eq!(kind.ext.as_deref(), Some("pdf"));
    }

    #[test]
    fn detects_docx_and_pptx_as_document() {
        let docx = detect_kind(&ooxml_head("word/document.xml"));
        assert_eq!(docx.category, Category::Document);
        assert_eq!(docx.ext.as_deref(), Some("docx"));

        let pptx = detect_kind(&ooxml_head("ppt/presentation.xml"));
        assert_eq!(pptx.category, Category::Document);
        assert_eq!(pptx.ext.as_deref(), Some("pptx"));
    }

    #[test]
    fn doc_matcher_maps_to_document() {
        assert_eq!(category_of(infer::MatcherType::Doc), Category::Document);
    }

    #[test]
    fn unknown_content_is_unknown() {
        assert_eq!(detect_kind(&[]).category, Category::Unknown);
        assert_eq!(
            detect_kind(b"plain text, not media").category,
            Category::Unknown
        );
    }

    #[test]
    fn text_document_falls_back_to_extension() {
        let dir = std::env::temp_dir();
        let path = dir.join("morph_detect_note.rtf");
        std::fs::write(&path, b"{\\rtf1 hello}").expect("write");
        let kind = detect_file(&path);
        let _ = std::fs::remove_file(&path);
        let kind = kind.expect("detect");
        assert_eq!(kind.category, Category::Document);
        assert_eq!(kind.ext.as_deref(), Some("rtf"));
    }

    #[test]
    fn real_ooxml_falls_back_to_extension() {
        // A real docx is a ZIP whose first entry may not be the one `infer`
        // expects, so magic bytes yield a generic "zip". The extension rescues it.
        let dir = std::env::temp_dir();
        let path = dir.join("morph_detect_report.docx");
        // ZIP local header with a non-OOXML first entry name.
        let mut bytes = vec![b'P', b'K', 0x03, 0x04];
        bytes.resize(0x1E, 0);
        bytes.extend_from_slice(b"[Content_Types].xml");
        std::fs::write(&path, &bytes).expect("write");
        let kind = detect_file(&path);
        let _ = std::fs::remove_file(&path);
        let kind = kind.expect("detect");
        assert_eq!(kind.category, Category::Document);
        assert_eq!(kind.ext.as_deref(), Some("docx"));
    }

    #[test]
    fn detection_ignores_extension_for_media() {
        let dir = std::env::temp_dir();
        let path = dir.join("morph_detect_png_as_txt.txt");
        std::fs::write(&path, PNG).expect("write");
        let kind = detect_file(&path);
        let _ = std::fs::remove_file(&path);
        // A PNG payload saved as .txt still reads as Image (magic wins).
        assert_eq!(kind.expect("detect").category, Category::Image);
    }
}
