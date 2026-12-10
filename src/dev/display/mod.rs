pub mod vga;
use core::sync::atomic::{AtomicUsize, Ordering};

/// Character-cell cursor position. Atomics let an interrupt handler print
/// without taking a lock that the interrupted code might already hold.
pub struct Point(pub AtomicUsize, pub AtomicUsize);

impl Point {
    pub const fn new(x: usize, y: usize) -> Self {
        Self(AtomicUsize::new(x), AtomicUsize::new(y))
    }

    pub fn get(&self) -> (usize, usize) {
        (
            self.0.load(Ordering::Relaxed),
            self.1.load(Ordering::Relaxed),
        )
    }

    pub fn set(&self, x: usize, y: usize) {
        self.0.store(x, Ordering::Relaxed);
        self.1.store(y, Ordering::Relaxed);
    }
}
