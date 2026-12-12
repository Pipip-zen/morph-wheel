//! Document engine wrapper via LibreOffice headless. E3-T06.
//!
//! Handles word-processing documents and PDF (PDF→DOCX/TXT, DOCX→PDF, PPTX→PDF)
//! by shelling out to `soffice`. LibreOffice names its own output after the
//! source stem, so we convert into the target directory then rename to the
//! conflict-free name the dispatcher picked.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::ConvertError;

/// Candidate `soffice.exe` locations when it is not on PATH (installer default).
const SOFFICE_CANDIDATES: &[&str] = &[
    "C:/Program Files/LibreOffice/program/soffice.exe",
    "C:/Program Files (x86)/LibreOffice/program/soffice.exe",
];

/// Resolves the `soffice` binary: `MORPH_SOFFICE` env, known install paths, then
/// bare name (relying on PATH).
fn soffice_binary() -> PathBuf {
    if let Some(p) = std::env::var_os("MORPH_SOFFICE") {
        return PathBuf::from(p);
    }
    // Plug-and-play: a portable LibreOffice dropped next to the app wins.
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    {
        for rel in [
            "LibreOffice/program/soffice.exe",
            "libreoffice/program/soffice.exe",
            "soffice.exe",
        ] {
            let candidate = dir.join(rel);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    for candidate in SOFFICE_CANDIDATES {
        if Path::new(candidate).exists() {
            return PathBuf::from(candidate);
        }
    }
    PathBuf::from("soffice")
}

/// A per-conversion LibreOffice user profile dir, so running instances don't
/// lock the default profile and break headless conversion.
fn user_profile_arg() -> String {
    let dir = std::env::temp_dir().join("morph_lo_profile");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.to_string_lossy().replace('\\', "/");
    format!("-env:UserInstallation=file:///{path}")
}

/// Source formats we refuse to turn into `pptx` (poor fidelity, per spec).
fn is_ppt_target(ext: &str) -> bool {
    matches!(ext, "ppt" | "pptx")
}

/// Converts `src` into `out` (extension `ext`) using LibreOffice headless.
pub fn convert(src: &Path, out: &Path, ext: &str) -> Result<(), ConvertError> {
    if is_ppt_target(ext) {
        return Err(ConvertError::Unsupported(
            "PDF → PPTX is not supported (use PPTX → PDF instead)".into(),
        ));
    }

    let out_dir = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut args = build_args(src, &out_dir, ext);
    args.insert(0, user_profile_arg());
    match spawn(&soffice_binary(), &args) {
        Err(ConvertError::ToolMissing { .. }) => {
            let bin = super::tools::ensure_soffice()?;
            spawn(&bin, &args)?;
        }
        other => other?,
    }

    // LibreOffice writes `{src_stem}.{ext}` into `--outdir`; move it to `out`.
    let produced = produced_path(src, &out_dir, ext);
    if produced == out {
        return Ok(());
    }
    if !produced.exists() {
        return Err(ConvertError::Failed {
            engine: "LibreOffice",
            message: format!("expected output {} was not created", produced.display()),
        });
    }
    if out.exists() {
        std::fs::remove_file(out).map_err(ConvertError::Io)?;
    }
    std::fs::rename(&produced, out).map_err(ConvertError::Io)?;
    Ok(())
}

/// Runs `soffice` with `args`, mapping spawn/exit failures to structured errors.
fn spawn(bin: &Path, args: &[String]) -> Result<(), ConvertError> {
    let output = match Command::new(bin).args(args).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ConvertError::ToolMissing {
                tool: "LibreOffice (soffice)",
                hint: "Install LibreOffice or let Morph download it automatically.",
            });
        }
        Err(e) => return Err(ConvertError::Io(e)),
    };
    if !output.status.success() {
        return Err(ConvertError::Failed {
            engine: "LibreOffice",
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    Ok(())
}

/// Builds the `soffice` argument list.
pub fn build_args(src: &Path, out_dir: &Path, ext: &str) -> Vec<String> {
    vec![
        "--headless".to_string(),
        "--convert-to".to_string(),
        ext.to_string(),
        "--outdir".to_string(),
        out_dir.to_string_lossy().into_owned(),
        src.to_string_lossy().into_owned(),
    ]
}

/// The path LibreOffice will write for `src` converted to `ext` in `dir`.
fn produced_path(src: &Path, dir: &Path, ext: &str) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    dir.join(format!("{stem}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_request_headless_convert() {
        let args = build_args(Path::new("a.docx"), Path::new("C:/out"), "pdf");
        assert_eq!(
            args,
            vec![
                "--headless".to_string(),
                "--convert-to".to_string(),
                "pdf".to_string(),
                "--outdir".to_string(),
                "C:/out".to_string(),
                "a.docx".to_string(),
            ]
        );
    }

    #[test]
    fn ppt_target_is_rejected_before_spawn() {
        let err = convert(Path::new("a.pdf"), Path::new("a_converted.pptx"), "pptx").unwrap_err();
        assert!(matches!(err, ConvertError::Unsupported(_)));
    }

    #[test]
    fn produced_path_uses_src_stem() {
        let p = produced_path(Path::new("C:/docs/report.docx"), Path::new("C:/out"), "pdf");
        assert_eq!(p, Path::new("C:/out/report.pdf"));
    }
}
