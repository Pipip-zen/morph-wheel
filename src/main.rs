mod clipboard;
mod config;
mod converter;
mod detect;
mod feedback;
mod input_hook;
mod overlay;
mod wheel;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

fn main() -> eframe::Result {
    let cfg = config::load();
    eprintln!(
        "config: trigger_hold_ms={} button={:?}",
        cfg.trigger_hold_ms, cfg.trigger_button
    );
    let (tx, rx) = channel();
    let hold = std::time::Duration::from_millis(cfg.trigger_hold_ms);
    let repaint: input_hook::RepaintHandle = Arc::new(Mutex::new(None));
    input_hook::spawn_hook(tx, hold, cfg.trigger_button, repaint.clone());
    let avail = converter::engine_availability();
    eprintln!(
        "tools: ffmpeg={} word={} powerpoint={}",
        avail.ffmpeg, avail.document, avail.powerpoint
    );
    overlay::run(rx, cfg, avail, repaint)
}
