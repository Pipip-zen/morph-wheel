//! Output path naming + anti-overwrite. E3-T04.
//!
//! Converted files are written next to the source as `{stem}_converted.{ext}`.
//! When that name is taken we append `(1)`, `(2)`, ... so an existing file is
//! never clobbered.

use std::path::{Path, PathBuf};

/// Stem fixed suffix that marks a Morph-produced file.
const SUFFIX: &str = "_converted";

/// Base candidate path for a conversion, before conflict resolution.
pub fn base_output_path(src: &Path, ext: &str) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let dir = src.parent().unwrap_or_else(|| Path::new("."));
    dir.join(format!("{stem}{SUFFIX}.{ext}"))
}

/// Candidate path with the `n`-th conflict counter applied (`n == 0` = base).
fn numbered(path: &Path, n: usize) -> PathBuf {
    if n == 0 {
        return path.to_path_buf();
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if ext.is_empty() {
        format!("{stem} ({n})")
    } else {
        format!("{stem} ({n}).{ext}")
    };
    path.with_file_name(name)
}

/// Returns a non-existing output path: the base name, or the first free
/// `(n)`-suffixed variant. Pure apart from the filesystem existence check.
pub fn output_path(src: &Path, ext: &str) -> PathBuf {
    let base = base_output_path(src, ext);
    if !base.exists() {
        return base;
    }
    for n in 1..=9_999 {
        let candidate = numbered(&base, n);
        if !candidate.exists() {
            return candidate;
        }
    }
    // Extremely unlikely: fall back to a timestamped name.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    base.with_file_name(format!(
        "{stamp}{SUFFIX}.{ext}",
        stamp = stamp,
        SUFFIX = SUFFIX,
        ext = ext
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn base_name_is_src_dir_with_suffix_and_ext() {
        let p = base_output_path(Path::new("C:/photos/cat.png"), "jpg");
        assert_eq!(p.file_name().unwrap(), "cat_converted.jpg");
    }

    #[test]
    fn free_base_is_returned_when_absent() {
        let dir = temp("morph_out_base_xyz");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("photo.png");
        fs::write(&src, b"x").unwrap();
        let out = output_path(&src, "jpg");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(out.file_name().unwrap(), "photo_converted.jpg");
    }

    #[test]
    fn existing_output_gets_numeric_suffix() {
        let dir = temp("morph_out_conflict_xyz");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("photo.png");
        fs::write(&src, b"x").unwrap();
        // Occupy the base name.
        fs::write(dir.join("photo_converted.jpg"), b"x").unwrap();

        let out = output_path(&src, "jpg");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(out.file_name().unwrap(), "photo_converted (1).jpg");
    }

    #[test]
    fn numbered_builds_expected_names() {
        let base = Path::new("a/b/photo_converted.png");
        assert_eq!(numbered(base, 0), base);
        assert_eq!(numbered(base, 2), Path::new("a/b/photo_converted (2).png"));
    }
}
