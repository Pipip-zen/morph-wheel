//! Microsoft PowerPoint engine via COM automation. E3-T06.
//!
//! Presentation → PDF drives PowerPoint because Word cannot open slides. Like
//! the Word engine, it shells out to PowerShell and passes paths via environment
//! variables. Presentations are opened with a window suppressed; the application
//! itself is never made visible.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::exec::run_with_timeout;
use super::ConvertError;

/// Slides with many images can take a while; allow a generous budget.
const POWERPOINT_TIMEOUT: Duration = Duration::from_secs(180);

/// Powerpnt.exe locations across common Microsoft Office installs.
const POWERPNT_CANDIDATES: &[&str] = &[
    "C:/Program Files/Microsoft Office/Root/Office16/POWERPNT.EXE",
    "C:/Program Files (x86)/Microsoft Office/Root/Office16/POWERPNT.EXE",
    "C:/Program Files/Microsoft Office/Office16/POWERPNT.EXE",
    "C:/Program Files/Microsoft Office/Office15/POWERPNT.EXE",
];

/// PowerPoint COM script. `Presentations.Open(src, ReadOnly, Untitled,
/// WithWindow)` with `WithWindow = $false` keeps slide windows hidden.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ppt = New-Object -ComObject PowerPoint.Application
try {
  $pres = $ppt.Presentations.Open($env:MORPH_PPT_SRC, $true, $false, $false)
  try {
    $pres.SaveAs($env:MORPH_PPT_OUT, [int]$env:MORPH_PPT_FMT)
  } finally {
    if ($pres) { $pres.Close() }
  }
} finally {
  if ($ppt) { $ppt.Quit() }
  [System.Runtime.InteropServices.Marshal]::ReleaseComObject($ppt) | Out-Null
}
"#;

/// Maps an output extension to a PowerPoint `PpSaveAsFileType` code.
fn saveas_format(ext: &str) -> Option<i32> {
    match ext.to_ascii_lowercase().as_str() {
        "pdf" => Some(32), // ppSaveAsPDF
        "pptx" => Some(24),
        _ => None,
    }
}

/// Whether `src` is a PowerPoint file (by extension).
pub fn handles(src: &Path) -> bool {
    src.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "ppt" | "pptx"))
        .unwrap_or(false)
}

fn powerpnt_path() -> Option<PathBuf> {
    POWERPNT_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

/// Whether Microsoft PowerPoint is installed (PATH, a known install path, or a
/// registered `PowerPoint.Application` ProgID).
pub fn available() -> bool {
    if super::tools::on_path("powerpnt.exe") {
        return true;
    }
    if powerpnt_path().is_some() {
        return true;
    }
    Command::new("reg")
        .args(["query", "HKCR\\PowerPoint.Application"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Converts `src` into `out` using PowerPoint, saving in the format implied by `ext`.
pub fn convert(src: &Path, out: &Path, ext: &str) -> Result<(), ConvertError> {
    let format = saveas_format(ext)
        .ok_or_else(|| ConvertError::Unsupported(format!("PowerPoint cannot export to .{ext}")))?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        SCRIPT,
    ])
    .env("MORPH_PPT_SRC", src)
    .env("MORPH_PPT_OUT", out)
    .env("MORPH_PPT_FMT", format.to_string());

    let (success, _stdout, stderr) = run_with_timeout(cmd, POWERPOINT_TIMEOUT, "PowerPoint")?;

    if !success {
        let message = match stderr.trim() {
            "" => "PowerPoint exited with an error".to_string(),
            trimmed => trimmed.to_string(),
        };
        return Err(ConvertError::Failed {
            engine: "PowerPoint",
            message,
        });
    }
    if !out.exists() {
        return Err(ConvertError::Failed {
            engine: "PowerPoint",
            message: "PowerPoint reported success but produced no output file".into(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_maps_to_pp_save_as_pdf() {
        assert_eq!(saveas_format("pdf"), Some(32));
        assert_eq!(saveas_format("PDF"), Some(32));
        assert_eq!(saveas_format("png"), None);
    }

    #[test]
    fn handles_detects_presentations() {
        assert!(handles(Path::new("deck.pptx")));
        assert!(handles(Path::new("deck.PPT")));
        assert!(!handles(Path::new("report.docx")));
        assert!(!handles(Path::new("photo.png")));
    }

    #[test]
    fn unsupported_target_is_rejected_before_spawn() {
        let err = convert(Path::new("a.pptx"), Path::new("a_converted.png"), "png").unwrap_err();
        assert!(matches!(err, ConvertError::Unsupported(_)));
    }
}
