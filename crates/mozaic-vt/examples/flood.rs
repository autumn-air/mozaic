use std::time::Instant;

use mozaic_vt::{Alacritty, VtEngine};

fn main() {
    let flood: String = (1..=300_000).map(|line| format!("{line}\r\n")).collect();
    let mut vt = Alacritty::new(137, 37, 10_000);
    let started = Instant::now();
    for piece in flood.as_bytes().chunks(16 * 1024) {
        vt.feed(piece);
    }
    println!("{} MB in {:?}", flood.len() / 1_000_000, started.elapsed());
}
