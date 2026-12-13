//! Process runner shared by the Office COM engines.
//!
//! Runs a child process, drains its output on separate threads (so a chatty
//! child cannot deadlock on a full pipe), and kills it if it overruns the
//! timeout — Office can hang on a modal dialog.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::ConvertError;

/// Runs `cmd`, capturing output, and kills it if it exceeds `timeout`. The
/// `engine` label is used in timeout error messages.
pub fn run_with_timeout(
    mut cmd: Command,
    timeout: Duration,
    engine: &'static str,
) -> Result<(bool, String, String), ConvertError> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ConvertError::ToolMissing {
                tool: "PowerShell",
                hint: "Windows PowerShell must be available to drive Office.",
            }
        } else {
            ConvertError::Io(e)
        }
    })?;

    let mut out_pipe = child.stdout.take().expect("stdout piped");
    let mut err_pipe = child.stderr.take().expect("stderr piped");
    let out_thread = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out_pipe.read_to_string(&mut s);
        s
    });
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err_pipe.read_to_string(&mut s);
        s
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ConvertError::Failed {
                        engine,
                        message: format!("timed out after {}s", timeout.as_secs()),
                    });
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(ConvertError::Io(e)),
        }
    };

    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    Ok((status.success(), stdout, stderr))
}

/// Makes `path` absolute without canonicalising (Office COM rejects relative
/// paths and the `\\?\` prefix that `canonicalize` adds on Windows).
pub fn absolute(path: &std::path::Path) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}
