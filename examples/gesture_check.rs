//! Simulasi gesture: hold middle 400ms lalu release. Untuk uji E0-T04.

use rdev::{simulate, Button, EventType};
use std::thread::sleep;
use std::time::Duration;

fn main() {
    println!("sim: move cursor");
    simulate(&EventType::MouseMove { x: 800.0, y: 500.0 }).unwrap();
    sleep(Duration::from_millis(100));

    println!("sim: middle press");
    simulate(&EventType::ButtonPress(Button::Middle)).unwrap();
    sleep(Duration::from_millis(400));

    println!("sim: middle release");
    simulate(&EventType::ButtonRelease(Button::Middle)).unwrap();
    sleep(Duration::from_millis(200));

    println!("sim: done");
}
