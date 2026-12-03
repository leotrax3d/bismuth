//! Hardware probe: colors every key, prints device info and logs key presses.
//! Run with `cargo run --example probe`. Press Ctrl+C to quit.

use bismuth::device::{DeviceCommand, DeviceEvent, DeviceHandle, KeyImage};

fn hue(i: usize, n: usize) -> [u8; 3] {
    let h = i as f32 / n as f32 * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let deck = DeviceHandle::spawn(|| {});
    println!("Bismuth probe – waiting for a device (Ctrl+C to quit)…");
    let mut colors: Vec<[u8; 3]> = Vec::new();
    let mut size = 72;
    for event in deck.events().iter() {
        match event {
            DeviceEvent::Searching => println!("No supported device found, waiting…"),
            DeviceEvent::Busy { model_name, elgato_app_running } => {
                println!("{model_name} found but busy{}",
                    if elgato_app_running { " – close the Elgato Stream Deck app" } else { "" });
            }
            DeviceEvent::Connected(info) => {
                println!("Connected: {} ({}×{} keys, {} px)", info.model_name,
                    info.layout.cols, info.layout.rows, info.layout.key_size);
                println!("  firmware: {}  serial: {}", info.firmware, info.serial);
                let n = info.layout.key_count();
                size = info.layout.key_size;
                colors = (0..n).map(|i| hue(i, n)).collect();
                deck.send(DeviceCommand::SetBrightness(70));
                for (k, c) in colors.iter().enumerate() {
                    deck.send(DeviceCommand::SetKeyImage { key: k as u8, image: KeyImage::solid(info.layout.key_size, *c) });
                }
            }
            DeviceEvent::Disconnected => println!("Disconnected"),
            DeviceEvent::KeyDown(k) => {
                println!("key {k:>2} down");
                deck.send(DeviceCommand::SetKeyImage { key: k, image: KeyImage::solid(size, [255, 255, 255]) });
            }
            DeviceEvent::KeyUp(k) => {
                println!("key {k:>2} up");
                if let Some(c) = colors.get(k as usize) {
                    deck.send(DeviceCommand::SetKeyImage { key: k, image: KeyImage::solid(size, *c) });
                }
            }
            DeviceEvent::Error(e) => eprintln!("error: {e}"),
        }
    }
}
