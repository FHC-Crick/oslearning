use core::{cell::UnsafeCell, sync::atomic::{AtomicUsize, Ordering}};
use alloc::vec::Vec;

use crate::task::sched::{self, TaskPtr};

pub struct Semaphore {
    cnt: AtomicUsize,
    waiters: UnsafeCell<Vec<TaskPtr>>,
}


// SAFETY: `waiters` is only accessed with interrupts disabled on a single core
// and never across a context switch, so the accesses never overlap.
unsafe impl Sync for Semaphore {}

impl Semaphore {
    pub const fn new(cnt: usize) -> Self {
        Self { cnt: AtomicUsize::new(cnt), waiters: UnsafeCell::new(Vec::new()) }
    }

    /// Acquire one token (P); blocks the current task until one is available.
    pub fn take(&self) {
        x86_64::instructions::interrupts::without_interrupts(|| {
            if self.cnt.load(Ordering::Relaxed) > 0 {
                self.cnt.fetch_sub(1, Ordering::Relaxed);
                return;
            }
            // SAFETY: interrupts are off, so no other task touches `waiters`.
            unsafe { (*self.waiters.get()).push(TaskPtr(sched::current_task())) };
            // `release` hands the token directly to us, so no re-check needed.
            // Parking inside the interrupts-off block prevents a lost wakeup.
            sched::park();
        });
    }

    /// Release one token (V) and wake one blocked task, if any.
    pub fn release(&self) {
        x86_64::instructions::interrupts::without_interrupts(|| {
            // SAFETY: interrupts are off, so no other task touches `waiters`.
            let waiters = unsafe { &mut *self.waiters.get() };
            if waiters.is_empty() {
                self.cnt.fetch_add(1, Ordering::Relaxed);
            } else {
                // Hand the token straight to the oldest waiter (FIFO) so the
                // releaser cannot re-acquire it before the waiter runs.
                let waiter = waiters.remove(0);
                sched::unpark(waiter.0);
            }
        });
    }

    /// Release a token without waking anyone or touching scheduler state, so
    /// it is safe in panic context where `release` might not be.
    pub unsafe fn force_release(&self) {
        self.cnt.fetch_add(1, Ordering::Relaxed);
    }
}
