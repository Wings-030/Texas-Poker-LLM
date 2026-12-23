//! cargo run --release --locked -p poker-ai --example measure
use poker_core::standard;
use std::time::Instant;
fn main() {
    let deck = standard();
    for seats in [2, 6, 9] {
        for n in [0, 5] {
            let mut seed = 123u32;
            let start = Instant::now();
            for _ in 0..50 {
                std::hint::black_box(
                    poker_ai::equity(&deck[..2], &deck[15..15 + n], seats - 1, 110, || {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        seed as f64 / 4294967296.
                    })
                    .unwrap(),
                );
            }
            println!(
                "{seats} players, {n} board cards: {:?} per 110 trials",
                start.elapsed() / 50
            );
        }
    }
}
