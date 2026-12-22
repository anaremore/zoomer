//! Checks rounds that were saved with `--record`: `cargo run --release -p identity
//! --example replay FILE...`

use std::time::Instant;

fn main() {
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).expect("the file can be read");
        // Automated runs have no player who could sign.
        let (who, recording) = match identity::open_recording(&data) {
            Ok((id, recording)) => (id.to_string(), recording),
            Err(e) => match sim::Recording::decode(&data) {
                Ok(recording) => ("nobody".into(), recording),
                Err(_) => {
                    println!("{path}: refused, {e:?}");
                    continue;
                }
            },
        };
        let seconds = f64::from(recording.end()) / f64::from(sim::TICK_RATE);
        println!("{path}: {} bytes for {seconds:.0} s, signed by {who}", data.len());
        println!("  {:?}\n  {:?}, helped by the bot: {}", recording.setup, recording.claim, recording.helped);
        let start = Instant::now();
        println!("  possible: {:?}, in {:?}", recording.check(), start.elapsed());
        let start = Instant::now();
        println!("  replayed: {:?}, in {:?}", recording.replay(), start.elapsed());
    }
}
