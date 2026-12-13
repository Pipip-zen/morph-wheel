//! FFmpeg media engine wrapper. E3-T02.
//!
//! Spawns FFmpeg as a subprocess to transcode audio/video, extract audio, or
//! export GIF. The dispatcher runs this off the UI thread; failures surface as
//! structured errors carrying FFmpeg's stderr.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::ConvertError;

/// Resolves FFmpeg: a portable bundle (next to the exe) or the provisioned
/// tools dir first, then PATH.
fn ffmpeg_binary() -> PathBuf {
    super::tools::locate("ffmpeg.exe").unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

/// Whether FFmpeg can be found next to the app, in the tools dir, or on `PATH`.
pub fn available() -> bool {
    super::tools::locate("ffmpeg.exe").is_some() || super::tools::on_path("ffmpeg.exe")
}

/// Builds FFmpeg args for `src` → `out`, overwriting any stale partial output.
///
/// `-hide_banner -loglevel error` keeps stderr to the decisive error lines
/// instead of the multi-screen version/configuration banner.
pub fn build_args(src: &Path, out: &Path) -> Vec<String> {
    vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        src.to_string_lossy().into_owned(),
        out.to_string_lossy().into_owned(),
    ]
}

/// Transcodes `src` into `out` using FFmpeg.
pub fn convert(src: &Path, out: &Path) -> Result<(), ConvertError> {
    let args = build_args(src, out);
    run(&ffmpeg_binary(), &args)?;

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
                hint: "Install FFmpeg and put it on PATH or next to Morph (tools/ffmpeg.exe).",
            });
        }
        Err(e) => return Err(ConvertError::Io(e)),
    };
    if !output.status.success() {
        return Err(ConvertError::Failed {
            engine: "FFmpeg",
            message: friendly_error(&String::from_utf8_lossy(&output.stderr)),
        });
    }
    Ok(())
}

/// Turns FFmpeg's stderr into a short, user-facing reason.
///
/// Video without an audio track is the common failure (MP4 → MP3); FFmpeg
/// reports it as "Output file does not contain any stream", which is opaque.
fn friendly_error(stderr: &str) -> String {
    let text = stderr.trim();
    if text.contains("does not contain any stream") {
        return "Sumber tidak punya stream yang cocok (mis. video tanpa audio)".to_string();
    }
    if text.is_empty() {
        return "FFmpeg exited with an error".to_string();
    }
    text.to_string()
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
                "-hide_banner".to_string(),
                "-loglevel".to_string(),
                "error".to_string(),
                "-y".to_string(),
                "-i".to_string(),
                "song.mp4".to_string(),
                "song_converted.mp3".to_string()
            ]
        );
    }

    #[test]
    fn no_stream_failure_gets_friendly_message() {
        let msg = friendly_error("[out#0/mp3] Output file does not contain any stream\nError opening output files: Invalid argument");
        assert!(msg.contains("tidak punya stream"), "got: {msg}");
        assert!(
            !msg.contains("Invalid argument"),
            "should not leak raw lines"
        );
    }
}
