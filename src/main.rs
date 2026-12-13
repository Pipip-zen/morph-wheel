mod clipboard;
mod config;
mod converter;
mod detect;
mod feedback;
mod input_hook;
mod overlay;
mod wheel;

use std::sync::mpsc::channel;

fn main() -> eframe::Result {
    let cfg = config::load();
    eprintln!("config: trigger_hold_ms={}", cfg.trigger_hold_ms);
    let (tx, rx) = channel();
    let hold = std::time::Duration::from_millis(cfg.trigger_hold_ms);
    input_hook::spawn_hook(tx, hold);
    overlay::run(rx)
}
