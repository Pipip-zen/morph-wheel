//! Magic bytes category detection. E2-T02.
//!
//! Detection is based purely on file contents (magic bytes), never the
//! extension, so a mislabeled file is categorized by what it really is.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Coarse media category that drives which wheel slices are enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Image,
    Audio,
    Video,
    /// Content not recognized as any supported media.
    Unknown,
}

/// Classifies an in-memory byte buffer by its magic bytes.
pub fn detect_bytes(bytes: &[u8]) -> Category {
    match infer::get(bytes).map(|t| t.matcher_type()) {
        Some(infer::MatcherType::Image) => Category::Image,
        Some(infer::MatcherType::Audio) => Category::Audio,
        Some(infer::MatcherType::Video) => Category::Video,
        _ => Category::Unknown,
    }
}

/// Reads the head of `path` and classifies it by content, ignoring the name.
pub fn detect_file(path: &Path) -> io::Result<Category> {
    let mut file = File::open(path)?;
    let mut head = [0u8; 8192];
    let n = file.read(&mut head)?;
    Ok(detect_bytes(&head[..n]))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Minimal magic-byte signatures for one type per category.
    const PNG: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    const WAV: &[u8] = b"RIFF\x24\x00\x00\x00WAVEfmt ";
    const MP4: &[u8] = &[
        0x00, 0x00, 0x00, 0x18, b'f', b't', b'y', b'p', b'i', b's', b'o', b'm', 0, 0, 0, 0,
    ];

    #[test]
    fn detects_image_audio_video() {
        assert_eq!(detect_bytes(PNG), Category::Image);
        assert_eq!(detect_bytes(WAV), Category::Audio);
        assert_eq!(detect_bytes(MP4), Category::Video);
    }

    #[test]
    fn unknown_content_is_unknown() {
        assert_eq!(detect_bytes(&[]), Category::Unknown);
        assert_eq!(
            detect_bytes(&[0x00, 0x01, 0x02, 0x03, 0x04]),
            Category::Unknown
        );
        assert_eq!(detect_bytes(b"plain text, not media"), Category::Unknown);
    }

    #[test]
    fn detection_ignores_extension() {
        // A PNG payload saved as `.txt` must still read as Image.
        let dir = std::env::temp_dir();
        let path = dir.join("morph_detect_png_as_txt.txt");
        std::fs::write(&path, PNG).expect("write temp");
        let result = detect_file(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(result.expect("detect"), Category::Image);
    }
}
