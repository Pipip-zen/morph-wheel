//! Document engine wrapper via LibreOffice headless. E3-T06.
//!
//! Handles word-processing documents (DOCX→PDF, PPTX→PDF, etc.) by shelling out
//! to `soffice`. LibreOffice names its own output after the source stem, so we
//! convert into the target directory then rename to the conflict-free name the
//! dispatcher picked.
//!
//! PDF is special: LibreOffice imports it as graphics (Draw) and has no text
//! export filter, so PDF→TXT uses a pure-Rust text extractor instead of soffice.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::ConvertError;

/// Candidate `soffice.exe` locations when it is not on PATH (installer default).
const SOFFICE_CANDIDATES: &[&str] = &[
    "C:/Program Files/LibreOffice/program/soffice.exe",
    "C:/Program Files (x86)/LibreOffice/program/soffice.exe",
];

/// Resolves the `soffice` binary: `MORPH_SOFFICE` env, a portable bundle next to
/// the app or a provisioned install, known install paths, then bare name.
fn soffice_binary() -> PathBuf {
    if let Some(p) = std::env::var_os("MORPH_SOFFICE") {
        return PathBuf::from(p);
    }
    if let Some(p) = super::tools::locate("soffice.exe") {
        return p;
    }
    for candidate in SOFFICE_CANDIDATES {
        if Path::new(candidate).exists() {
            return PathBuf::from(candidate);
        }
    }
    PathBuf::from("soffice")
}

/// Whether LibreOffice can be found via `MORPH_SOFFICE`, a portable bundle, a
/// known install path, or `PATH`.
pub fn available() -> bool {
    if std::env::var_os("MORPH_SOFFICE").is_some() {
        return true;
    }
    if super::tools::locate("soffice.exe").is_some() {
        return true;
    }
    if SOFFICE_CANDIDATES.iter().any(|p| Path::new(p).exists()) {
        return true;
    }
    super::tools::on_path("soffice.exe")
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

/// Whether `src` is a PDF (by extension).
fn is_pdf(src: &Path) -> bool {
    src.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Extracts a PDF's text layer into `out` (UTF-8).
fn pdf_to_text(src: &Path, out: &Path) -> Result<(), ConvertError> {
    let bytes = std::fs::read(src).map_err(ConvertError::Io)?;
    let text = pdf_extract::extract_text_from_mem(&bytes).map_err(|e| ConvertError::Failed {
        engine: "PDF",
        message: e.to_string(),
    })?;
    std::fs::write(out, text).map_err(ConvertError::Io)?;
    Ok(())
}

/// Converts `src` into `out` (extension `ext`) using LibreOffice headless.
pub fn convert(src: &Path, out: &Path, ext: &str) -> Result<(), ConvertError> {
    if is_ppt_target(ext) {
        return Err(ConvertError::Unsupported(
            "PDF → PPTX is not supported (use PPTX → PDF instead)".into(),
        ));
    }

    // LibreOffice can't extract PDF text; do it directly.
    if ext.eq_ignore_ascii_case("txt") && is_pdf(src) {
        return pdf_to_text(src, out);
    }

    let out_dir = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut args = build_args(src, &out_dir, ext);
    args.insert(0, user_profile_arg());
    spawn(&soffice_binary(), &args)?;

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
                hint: "Install LibreOffice and put it on PATH or next to Morph (tools/).",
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

    /// Builds a minimal valid one-page PDF with a text layer ("Hello Morph").
    fn minimal_pdf() -> Vec<u8> {
        let content = "BT /F1 18 Tf 20 100 Td (Hello Morph) Tj ET";
        let objs = vec![
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n"
                .to_string(),
            format!(
                "4 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n",
                content.len(),
                content
            ),
            "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
        ];

        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for obj in &objs {
            offsets.push(pdf.len());
            pdf.push_str(obj);
        }
        let xref_pos = pdf.len();
        pdf.push_str(&format!("xref\n0 {}\n", objs.len() + 1));
        pdf.push_str("0000000000 65535 f \n");
        for off in &offsets {
            pdf.push_str(&format!("{off:010} 00000 n \n"));
        }
        pdf.push_str(&format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF",
            objs.len() + 1,
            xref_pos
        ));
        pdf.into_bytes()
    }

    #[test]
    fn pdf_to_text_extracts_real_text() {
        let dir = std::env::temp_dir().join("morph_pdf_to_text_test");
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("in.pdf");
        let out = dir.join("out.txt");
        std::fs::write(&src, minimal_pdf()).unwrap();

        pdf_to_text(&src, &out).expect("extract");
        let text = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("Hello Morph"), "extracted text: {text:?}");
    }
}
