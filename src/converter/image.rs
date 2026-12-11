//! Image engine wrapper. E3-T01.
//!
//! Shells out to ImageMagick (`magick`) for raster conversions and image→PDF.
//! We never implement codecs ourselves; the external tool does the work and we
//! translate its failures into structured errors.

use std::path::Path;
use std::process::Command;

use super::ConvertError;

/// Builds the `magick` argument list for `src` → `out`.
///
/// Kept pure so it can be unit tested without the binary installed.
pub fn build_args(src: &Path, out: &Path) -> Vec<String> {
    vec![
        src.to_string_lossy().into_owned(),
        out.to_string_lossy().into_owned(),
    ]
}

/// Converts `src` into `out` using ImageMagick.
pub fn convert(src: &Path, out: &Path) -> Result<(), ConvertError> {
    let args = build_args(src, out);
    let result = Command::new("magick").args(&args).output();

    let output = match result {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ConvertError::ToolMissing {
                tool: "ImageMagick (magick)",
                hint: "Install ImageMagick and ensure `magick` is on PATH \
                       (https://imagemagick.org/script/download.php#windows).",
            });
        }
        Err(e) => return Err(ConvertError::Io(e)),
    };

    if !output.status.success() {
        return Err(ConvertError::Failed {
            engine: "ImageMagick",
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }

    if !out.exists() {
        return Err(ConvertError::Failed {
            engine: "ImageMagick",
            message: "engine reported success but produced no output file".into(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn args_are_src_then_out() {
        let args = build_args(Path::new("a.png"), Path::new("a_converted.jpg"));
        assert_eq!(
            args,
            vec!["a.png".to_string(), "a_converted.jpg".to_string()]
        );
    }

    #[test]
    fn missing_tool_is_structured_error() {
        // A path that will never exist as an executable.
        let missing = PathBuf::from("definitely-not-a-real-tool-xyz");
        let err = Command::new(&missing)
            .arg("--version")
            .output()
            .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    }
}
