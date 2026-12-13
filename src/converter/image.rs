//! Image engine wrapper. E3-T01.
//!
//! Pure-Rust raster conversion via the `image` crate, so common formats work
//! without an external binary. Image→PDF is not offered in Office mode, so this
//! module only ever writes raster formats.

use std::path::Path;

use super::ConvertError;

/// Maps an output extension to an `image` format.
fn format_for(ext: &str) -> Option<image::ImageFormat> {
    image::ImageFormat::from_extension(ext)
}

/// Converts `src` into `out`, choosing the encoding from `out`'s extension.
pub fn convert(src: &Path, out: &Path) -> Result<(), ConvertError> {
    let ext = out
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let format = format_for(&ext)
        .ok_or_else(|| ConvertError::Unsupported(format!("no image encoder for .{ext}")))?;

    let img = image::open(src).map_err(|e| ConvertError::Failed {
        engine: "image",
        message: e.to_string(),
    })?;

    img.save_with_format(out, format)
        .map_err(|e| ConvertError::Failed {
            engine: "image",
            message: e.to_string(),
        })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    fn write_sample_png(path: &Path) {
        let mut img = RgbaImage::new(4, 4);
        for x in 0..4 {
            for y in 0..4 {
                img.put_pixel(x, y, Rgba([x as u8 * 60, y as u8 * 60, 128, 255]));
            }
        }
        img.save(path).expect("write sample png");
    }

    #[test]
    fn converts_png_to_jpg_bitmap_and_tiff() {
        let dir = std::env::temp_dir().join("morph_img_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("sample.png");
        write_sample_png(&src);

        for ext in ["jpg", "bmp", "tiff", "webp"] {
            let out = dir.join(format!("sample_out.{ext}"));
            convert(&src, &out).unwrap_or_else(|e| panic!("png→{ext} failed: {e}"));
            assert!(out.exists(), "png→{ext} produced no file");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_target_extension_is_unsupported() {
        let src = temp("morph_img_unknown_src.png");
        let mut img = RgbaImage::new(2, 2);
        img.put_pixel(0, 0, Rgba([1, 2, 3, 255]));
        img.save(&src).unwrap();
        let out = temp("morph_img_unknown_out.zzz");
        let err = convert(&src, &out).unwrap_err();
        let _ = std::fs::remove_file(&src);
        assert!(matches!(err, ConvertError::Unsupported(_)));
    }

    #[test]
    fn missing_source_is_failed_error() {
        let out = temp("morph_img_missing_out.png");
        let err = convert(&temp("morph_no_such_source_xyz.png"), &out).unwrap_err();
        assert!(matches!(err, ConvertError::Failed { .. }));
    }
}
