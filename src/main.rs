mod clipboard;
mod config;
mod converter;
mod detect;
mod feedback;
mod input_hook;
mod overlay;
mod wheel;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn main() {
    println!("Morph hook spike. Hold middle button; Ctrl+C to quit.");

    input_hook::spawn_hook(|event| {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        match event {
            input_hook::GestureEvent::Press => println!("[{ts}] middle press"),
            input_hook::GestureEvent::Release { hold } => {
                println!("[{ts}] middle release, hold={}ms", hold.as_millis())
            }
        }
    });

    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}
