//! FFmpeg media engine wrapper. E3-T02.
//!
//! Spawns FFmpeg as a subprocess to transcode audio/video, extract audio, or
//! export GIF. The dispatcher runs this off the UI thread; failures surface as
//! structured errors carrying FFmpeg's stderr.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::ConvertError;

/// Resolves FFmpeg: `ffmpeg.exe` next to the app (bundled) first, then PATH.
fn ffmpeg_binary() -> PathBuf {
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
    {
        let bundled = dir.join("ffmpeg.exe");
        if bundled.exists() {
            return bundled;
        }
    }
    PathBuf::from("ffmpeg")
}

/// Builds FFmpeg args for `src` → `out`, overwriting any stale partial output.
pub fn build_args(src: &Path, out: &Path) -> Vec<String> {
    vec![
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
        out.to_string_lossy().into_owned(),
    ]
}

/// Transcodes `src` into `out` using FFmpeg.
pub fn convert(src: &Path, out: &Path) -> Result<(), ConvertError> {
    let args = build_args(src, out);

    match run(&ffmpeg_binary(), &args) {
        // Not installed: provision it on demand, then retry once.
        Err(ConvertError::ToolMissing { .. }) => {
            let bin = super::tools::ensure_ffmpeg()?;
            run(&bin, &args)?;
        }
        other => other?,
    }

    if !out.exists() {
        return Err(ConvertError::Failed {
            engine: "FFmpeg",
            message: "engine reported success but produced no output file".into(),
        });
    }
    Ok(())
}

/// Runs FFmpeg with `args`, mapping spawn/exit failures to structured errors.
fn run(bin: &Path, args: &[String]) -> Result<(), ConvertError> {
    let output = match Command::new(bin).args(args).output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ConvertError::ToolMissing {
                tool: "FFmpeg",
                hint: "Install FFmpeg or let Morph download it automatically.",
            });
        }
        Err(e) => return Err(ConvertError::Io(e)),
    };
    if !output.status.success() {
        return Err(ConvertError::Failed {
            engine: "FFmpeg",
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_overwrite_input_output() {
        let args = build_args(Path::new("song.mp4"), Path::new("song_converted.mp3"));
        assert_eq!(
            args,
            vec![
                "-y".to_string(),
                "-i".to_string(),
                "song.mp4".to_string(),
                "song_converted.mp3".to_string()
            ]
        );
    }
}
