mod clipboard;
mod config;
mod converter;
mod detect;
mod feedback;
mod input_hook;
mod overlay;
mod wheel;

fn main() -> eframe::Result {
    overlay::run()
}
