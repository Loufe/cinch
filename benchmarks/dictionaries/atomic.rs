use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::thread;

fn main() {
    let count: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let workers: i64 = std::env::args().nth(2).unwrap().parse().unwrap();
    let cell = AtomicI64::new(0);
    let bump = || {
        for _ in 0..count {
            cell.fetch_add(1, Relaxed);
        }
    };
    if workers == 1 {
        bump();
    } else {
        thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(bump);
            }
        });
    }
    assert_eq!(cell.load(Relaxed), count * workers);
}
