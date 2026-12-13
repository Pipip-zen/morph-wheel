//! Microsoft Word engine via COM automation. E3-T06.
//!
//! Windows target users usually already have Microsoft Office, so document
//! conversion drives Word through its COM automation interface instead of
//! bundling LibreOffice. We launch a small PowerShell script (no extra Rust
//! dependency) that opens the file read-only and saves it as the target format.
//!
//! Word cannot open PDF or presentations, so PDF→TXT is handled elsewhere (pure
//! Rust) and presentations go through the PowerPoint engine.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::exec::run_with_timeout;
use super::ConvertError;

/// How long to let Word finish before killing it (large documents are slow).
const WORD_TIMEOUT: Duration = Duration::from_secs(180);

/// Winword.exe locations across common Microsoft Office installs.
const WINWORD_CANDIDATES: &[&str] = &[
    "C:/Program Files/Microsoft Office/Root/Office16/WINWORD.EXE",
    "C:/Program Files (x86)/Microsoft Office/Root/Office16/WINWORD.EXE",
    "C:/Program Files/Microsoft Office/Office16/WINWORD.EXE",
    "C:/Program Files/Microsoft Office/Office15/WINWORD.EXE",
];

/// PowerShell COM script. Paths and the format code are passed through
/// environment variables so filenames with spaces or parentheses never need
/// shell quoting.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$word = New-Object -ComObject Word.Application
$word.Visible = $false
$word.DisplayAlerts = 0
$word.AutomationSecurity = 3
try {
  $doc = $word.Documents.Open($env:MORPH_WORD_SRC, $false, $true)
  try {
    $doc.SaveAs2($env:MORPH_WORD_OUT, [int]$env:MORPH_WORD_FMT)
  } finally {
    if ($doc) { $doc.Close($false) }
  }
} finally {
  if ($word) { $word.Quit() }
  [System.Runtime.InteropServices.Marshal]::ReleaseComObject($word) | Out-Null
}
"#;

/// Maps an output extension to a Word `WdSaveFormat` code.
fn saveas_format(ext: &str) -> Option<i32> {
    match ext.to_ascii_lowercase().as_str() {
        "pdf" => Some(17),  // wdFormatPDF
        "rtf" => Some(6),   // wdFormatRTF
        "txt" => Some(2),   // wdFormatText
        "docx" => Some(16), // wdFormatDocumentDefault
        "odt" => Some(23),  // wdFormatOpenDocumentText
        _ => None,
    }
}

fn winword_path() -> Option<PathBuf> {
    WINWORD_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

/// Whether Microsoft Word is installed (PATH, a known install path, or a
/// registered `Word.Application` ProgID).
pub fn available() -> bool {
    if super::tools::on_path("winword.exe") {
        return true;
    }
    if winword_path().is_some() {
        return true;
    }
    Command::new("reg")
        .args(["query", "HKCR\\Word.Application"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Converts `src` into `out` using Word, saving in the format implied by `ext`.
pub fn convert(src: &Path, out: &Path, ext: &str) -> Result<(), ConvertError> {
    let format = saveas_format(ext)
        .ok_or_else(|| ConvertError::Unsupported(format!("Word cannot export to .{ext}")))?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        SCRIPT,
    ])
    .env("MORPH_WORD_SRC", src)
    .env("MORPH_WORD_OUT", out)
    .env("MORPH_WORD_FMT", format.to_string());

    let (success, _stdout, stderr) = run_with_timeout(cmd, WORD_TIMEOUT, "Word")?;

    if !success {
        let message = match stderr.trim() {
            "" => "Word exited with an error".to_string(),
            trimmed => trimmed.to_string(),
        };
        return Err(ConvertError::Failed {
            engine: "Word",
            message,
        });
    }
    if !out.exists() {
        return Err(ConvertError::Failed {
            engine: "Word",
            message: "Word reported success but produced no output file".into(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_map_to_word_save_codes() {
        assert_eq!(saveas_format("pdf"), Some(17));
        assert_eq!(saveas_format("PDF"), Some(17));
        assert_eq!(saveas_format("rtf"), Some(6));
        assert_eq!(saveas_format("txt"), Some(2));
        assert_eq!(saveas_format("odt"), Some(23));
        assert_eq!(saveas_format("docx"), Some(16));
        assert_eq!(saveas_format("pptx"), None);
        assert_eq!(saveas_format("png"), None);
    }

    #[test]
    fn script_disables_ui_and_saves() {
        assert!(SCRIPT.contains("Word.Application"));
        assert!(SCRIPT.contains("Visible = $false"));
        assert!(SCRIPT.contains("SaveAs2"));
        assert!(SCRIPT.contains("$env:MORPH_WORD_SRC"));
    }

    #[test]
    fn unsupported_target_is_rejected_before_spawn() {
        let err = convert(Path::new("a.docx"), Path::new("a_converted.pptx"), "pptx").unwrap_err();
        assert!(matches!(err, ConvertError::Unsupported(_)));
    }
}
