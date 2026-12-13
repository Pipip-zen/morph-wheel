//! PDF text extraction. E3-T06.
//!
//! Word cannot open PDFs and there is no DRM-free way to extract their text via
//! Office, so PDF → TXT is done in pure Rust with `pdf-extract`, independent of
//! any external tool.

use std::path::Path;

use super::ConvertError;

/// Whether `src` is a PDF (by extension).
pub fn is_pdf(src: &Path) -> bool {
    src.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Extracts a PDF's text layer into `out` (UTF-8).
pub fn extract_pdf_text(src: &Path, out: &Path) -> Result<(), ConvertError> {
    let bytes = std::fs::read(src).map_err(ConvertError::Io)?;
    let text = pdf_extract::extract_text_from_mem(&bytes).map_err(|e| ConvertError::Failed {
        engine: "PDF",
        message: e.to_string(),
    })?;
    std::fs::write(out, text).map_err(ConvertError::Io)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_pdf_by_extension() {
        assert!(is_pdf(Path::new("report.PDF")));
        assert!(!is_pdf(Path::new("report.docx")));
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

        extract_pdf_text(&src, &out).expect("extract");
        let text = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("Hello Morph"), "extracted text: {text:?}");
    }
}
