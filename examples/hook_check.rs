//! Uji hook + gesture end-to-end tanpa UI: simulate hold, cek event.

use morph::config::TriggerButton;
use morph::input_hook::{spawn_hook, RepaintHandle};
use rdev::{simulate, Button, EventType};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn main() {
    let (tx, rx) = channel();
    let repaint: RepaintHandle = Arc::new(Mutex::new(None));
    spawn_hook(
        tx,
        Duration::from_millis(150),
        TriggerButton::Middle,
        repaint,
    );
    sleep(Duration::from_millis(300)); // hook siap

    let t0 = Instant::now();
    println!("[{:?}] simulate move", t0.elapsed());
    simulate(&EventType::MouseMove { x: 800.0, y: 500.0 }).unwrap();
    sleep(Duration::from_millis(100));

    println!("[{:?}] simulate press", t0.elapsed());
    simulate(&EventType::ButtonPress(Button::Middle)).unwrap();

    sleep(Duration::from_millis(400));
    println!("[{:?}] simulate release", t0.elapsed());
    simulate(&EventType::ButtonRelease(Button::Middle)).unwrap();

    sleep(Duration::from_millis(200));

    // Drain: harus dapat ShowWheel lalu Confirm.
    while let Ok(event) = rx.try_recv() {
        println!("[{:?}] got {:?}", t0.elapsed(), event);
    }

    // Skenario cancel: press, tunggu show, Esc.
    simulate(&EventType::ButtonPress(Button::Middle)).unwrap();
    sleep(Duration::from_millis(300));
    simulate(&EventType::KeyPress(rdev::Key::Escape)).unwrap();
    sleep(Duration::from_millis(100));
    simulate(&EventType::ButtonRelease(Button::Middle)).unwrap();
    sleep(Duration::from_millis(200));
    while let Ok(event) = rx.try_recv() {
        println!("[{:?}] got {:?}", t0.elapsed(), event);
    }
    println!("done");
}
