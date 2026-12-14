use core::{
    ptr::null_mut,
    sync::atomic::{AtomicPtr, Ordering},
};

use crate::task::{Task, TaskArgs};

/// The idle task never enters a ready queue; the scheduler falls back to it
/// when nothing else is runnable.
pub(super) static IDLE_TASK: AtomicPtr<Task> = AtomicPtr::new(null_mut());

fn idle_task(_args: TaskArgs) -> ! {
    loop {
        // Woken by the next timer tick, which then reschedules.
        x86_64::instructions::hlt();
    }
}

pub fn init() {
    let idle = Task::new(idle_task, &[]);
    IDLE_TASK.store(idle, Ordering::Relaxed);
}
