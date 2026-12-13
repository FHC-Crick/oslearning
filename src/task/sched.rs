use alloc::vec::Vec;

use crate::task::{Task, TASK_STACK_SIZE, context::TaskContext};

/// Raw task pointers in the ready queue. `*mut Task` is `!Send`, but the queue
/// is only touched on a single core, never concurrently from two CPU threads.
#[repr(transparent)]
pub(super) struct TaskPtr(pub(super) *mut Task);
unsafe impl Send for TaskPtr {}

pub(super) static TASK_READY_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());

/// The TCB sits at the base of the task's power-of-two aligned kernel stack,
/// so masking `rsp` yields its address directly.
pub fn current_task() -> *mut Task {
    let rsp: u64;
    unsafe { core::arch::asm!("mov {}, rsp", out(reg) rsp, options(nomem, nostack)) };
    (rsp & !(TASK_STACK_SIZE as u64 - 1)) as *mut Task
}

/// Yield task and put it to ready queue.
pub fn yield_now() {
    let cur = current_task();

    // Re-lock only around queue bookkeeping: the spin lock must not stay held
    // across the switch, or the next task would find it locked forever. IF is
    // cleared while the lock is held so a timer tick cannot re-enter
    // `yield_now` on this core and spin on the same lock.
    let next = x86_64::instructions::interrupts::without_interrupts(|| {
        let mut queue = TASK_READY_QUEUE.lock();
        queue.push(TaskPtr(cur));
        queue.remove(0).0
    });

    // SAFETY: `cur` was just moved into the ready queue, so its context stays
    // alive; `next` was taken out of the queue and is this task's until it
    // yields again.
    unsafe { switch_context(&mut (*cur).context, &(*next).context) };
}

/// Start task scheduler. Never returns.
pub fn start_scheduler() -> ! {
    assert!(
        !TASK_READY_QUEUE.lock().is_empty(),
        "start_scheduler called with no tasks"
    );

    let next = TASK_READY_QUEUE.lock().remove(0).0;

    // The boot context is saved once and never resumed.
    let mut boot_context = TaskContext::empty();
    unsafe { switch_context(&mut boot_context, &(*next).context) };

    unreachable!("scheduler: resumed the boot context");
}

/// First code a fresh task runs: `TaskContext::new` puts this address where
/// `switch_context` returns to.
pub(crate) extern "C" fn task_entry_trampoline() -> ! {
    // SAFETY: `current_task` masks the live `rsp`, which switch_context has
    // already pointed at the TCB's stack; only one task runs on a single core.
    let task = unsafe { &*current_task() };
    (task.entry)(task.args.clone())
}

/// Save rflags and callee-saved registers on the old stack, swap stacks,
/// restore. RFLAGS matters because tasks are switched from an IRQ handler
/// (IF clear); without restoring it the resumed task would run with
/// interrupts off.
#[unsafe(naked)]
extern "C" fn switch_context(_old: *mut TaskContext, _new: *const TaskContext) {
    core::arch::naked_asm!(
        // rdi = old, rsi = new.
        "pushfq",
        "push rbx",
        "push rbp",
        "push r12",
        "push r13",
        "push r14",
        "push r15",
        "mov [rdi], rsp",
        "mov rsp, [rsi]",
        "pop r15",
        "pop r14",
        "pop r13",
        "pop r12",
        "pop rbp",
        "pop rbx",
        "popfq",
        "ret",
    );
}
