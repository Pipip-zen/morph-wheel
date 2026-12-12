//! On-demand tool provisioning. E3-T02 / E3-T06.
//!
//! Keeps Morph plug-and-play: when a conversion needs FFmpeg or LibreOffice and
//! it isn't already present, we download it into `%LOCALAPPDATA%/morph/tools`
//! using Windows' own `curl.exe` / `tar.exe` / `msiexec.exe` (no extra crates).
//!
//! Downloads happen on the worker thread, never the UI thread.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::ConvertError;

/// Official per-release FFmpeg static build (BtbN, GPL). Pinned to the `latest`
/// rolling tag so it keeps resolving.
const FFMPEG_URL: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";

/// LibreOffice Windows MSI. Must track the current `stable/` release: only the
/// latest lives there, older versions get dropped from the mirror. Bump when it
/// moves (see https://download.documentfoundation.org/libreoffice/stable/).
const LIBREOFFICE_URL: &str =
    "https://download.documentfoundation.org/libreoffice/stable/26.8.3/win/x86_64/LibreOffice_26.8.3_Win_x86-64.msi";

/// Root folder for provisioned tools.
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

/// Locates a provisioned tool `name` (e.g. `ffmpeg.exe`, `soffice.exe`).
///
/// Search order keeps the app portable: a tool bundled next to the executable
/// (including the PortableApps `LibreOfficePortable` layout) wins, then the
/// auto-provisioned tools dir. Returns `None` so callers can fall back to PATH.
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
        // A bundled tools dir beside the exe (any nested layout).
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

fn curl_download(url: &str, dest: &Path) -> Result<(), ConvertError> {
    // Mirror connections reset intermittently; retry a few times, resuming any
    // partial file (`-C -`) so a dropped transfer picks up where it left off.
    let mut last = String::new();
    for attempt in 1..=5 {
        let status = Command::new("curl")
            .args(["-L", "--fail", "--silent", "--show-error", "-C", "-", "-o"])
            .arg(dest)
            .arg(url)
            .status()
            .map_err(|e| ConvertError::Failed {
                engine: "download",
                message: format!("curl unavailable: {e}"),
            })?;
        if status.success() {
            return Ok(());
        }
        last = format!("attempt {attempt} failed");
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    Err(ConvertError::Failed {
        engine: "download",
        message: format!("failed to download {url} ({last})"),
    })
}

/// Ensures `ffmpeg.exe` is available, downloading + extracting on first use.
pub fn ensure_ffmpeg() -> Result<PathBuf, ConvertError> {
    let dir = tools_dir();
    if let Some(existing) = find_file(&dir, "ffmpeg.exe", 4) {
        return Ok(existing);
    }

    let zip = dir.join("ffmpeg.zip");
    curl_download(FFMPEG_URL, &zip)?;

    let status = Command::new("tar")
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&dir)
        .status()
        .map_err(ConvertError::Io)?;
    let _ = std::fs::remove_file(&zip);
    if !status.success() {
        return Err(ConvertError::Failed {
            engine: "download",
            message: "failed to extract FFmpeg archive".into(),
        });
    }

    find_file(&dir, "ffmpeg.exe", 4).ok_or(ConvertError::ToolMissing {
        tool: "FFmpeg",
        hint: "Automatic download failed; install FFmpeg manually and add it to PATH.",
    })
}

/// Ensures `soffice.exe` is available, downloading + admin-extracting the MSI on
/// first use. Administrative install extracts files without a system install.
pub fn ensure_soffice() -> Result<PathBuf, ConvertError> {
    let dir = tools_dir();
    if let Some(existing) = find_file(&dir, "soffice.exe", 6) {
        return Ok(existing);
    }

    let msi = dir.join("libreoffice.msi");
    curl_download(LIBREOFFICE_URL, &msi)?;

    let target = dir.join("libreoffice");
    let _ = std::fs::create_dir_all(&target);
    // /a = administrative install (extract), /qn = quiet.
    let status = Command::new("msiexec")
        .arg("/a")
        .arg(&msi)
        .arg("/qn")
        .arg(format!("TARGETDIR={}", target.display()))
        .status()
        .map_err(ConvertError::Io)?;
    let _ = std::fs::remove_file(&msi);
    if !status.success() {
        return Err(ConvertError::Failed {
            engine: "download",
            message: "failed to extract LibreOffice (may need admin or a valid URL)".into(),
        });
    }

    find_file(&dir, "soffice.exe", 8).ok_or(ConvertError::ToolMissing {
        tool: "LibreOffice (soffice)",
        hint: "Automatic download failed; install LibreOffice manually.",
    })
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
