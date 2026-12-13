//! Tool discovery. E3-T02 / E3-T06.
//!
//! Morph never downloads anything at runtime. FFmpeg and LibreOffice are
//! expected to be installed by the user (PATH or `tools/` next to the exe).
//! This module only locates them.

use std::path::{Path, PathBuf};

/// Root folder for user-provided tools next to the executable.
pub fn tools_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("morph").join("tools");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Directory of the running executable: the root of a portable bundle.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Locates a tool `name` (e.g. `ffmpeg.exe`, `soffice.exe`).
///
/// Search order keeps the app portable: a tool bundled next to the executable
/// (including the PortableApps `LibreOfficePortable` layout) wins, then the
/// user tools dir. Returns `None` so callers can fall back to PATH.
pub fn locate(name: &str) -> Option<PathBuf> {
    if let Some(dir) = exe_dir() {
        for rel in [
            name.to_string(),
            format!("tools/{name}"),
            format!("LibreOffice/program/{name}"),
            format!("libreoffice/program/{name}"),
            format!("LibreOfficePortable/App/libreoffice/program/{name}"),
        ] {
            let candidate = dir.join(rel);
            if candidate.exists() {
                return Some(candidate);
            }
        }
        if let Some(found) = find_file(&dir.join("tools"), name, 8) {
            return Some(found);
        }
    }
    find_file(&tools_dir(), name, 8)
}

/// Depth-limited recursive search for a file name under `dir`.
fn find_file(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case(name))
            .unwrap_or(false)
        {
            return Some(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_file(&sub, name, depth - 1) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_file_is_depth_limited_and_case_insensitive() {
        let dir = std::env::temp_dir().join("morph_tools_find_test");
        let _ = std::fs::remove_dir_all(&dir);
        let nested = dir.join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();
        let target = nested.join("FFMPEG.EXE");
        std::fs::write(&target, b"x").unwrap();

        let found = find_file(&dir, "ffmpeg.exe", 4);
        let found_shallow = find_file(&dir, "ffmpeg.exe", 1);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(found.as_deref(), Some(target.as_path()));
        assert!(found_shallow.is_none(), "depth limit should stop search");
    }

    #[test]
    fn tools_dir_is_under_localappdata() {
        let d = tools_dir();
        assert!(d.ends_with(Path::new("morph").join("tools")));
    }
}
