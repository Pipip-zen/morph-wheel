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
    let (tx, rx) = channel();
    input_hook::spawn_hook(tx);
    overlay::run(rx)
}
