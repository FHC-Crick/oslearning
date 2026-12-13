use core::sync::atomic::Ordering;

use alloc::vec::Vec;

use crate::{println, task::{TASK_STACK_SIZE, Task, context::TaskContext, idle::IDLE_TASK}};

/// Raw task pointers in the ready queue. `*mut Task` is `!Send`, but the queue
/// is only touched on a single core, never concurrently from two CPU threads.
#[repr(transparent)]
pub(super) struct TaskPtr(pub(super) *mut Task);
unsafe impl Send for TaskPtr {}

pub(super) static TASK_READY_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());
static TASK_DELAYED_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());
static TASK_PARKED_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());
static TASK_EXITED_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());

/// The TCB sits at the base of the task's power-of-two aligned kernel stack,
/// so masking `rsp` yields its address directly.
pub fn current_task() -> *mut Task {
    let rsp: u64;
    unsafe { core::arch::asm!("mov {}, rsp", out(reg) rsp, options(nomem, nostack)) };
    (rsp & !(TASK_STACK_SIZE as u64 - 1)) as *mut Task
}

/// Yield task and put it to ready queue. When nothing else is runnable, hand
/// the CPU to the idle task instead.
pub fn yield_now() {
    let cur = current_task();
    let idle = IDLE_TASK.load(Ordering::Relaxed);
    assert!(!idle.is_null(), "yield_now called before init_idle");

    // Re-lock only around queue bookkeeping: the spin lock must not stay held
    // across the switch, or the next task would find it locked forever. IF is
    // cleared while the lock is held so a timer tick cannot re-enter
    // `yield_now` on this core and spin on the same lock. Take the next task
    // before re-queueing `cur`, so an empty queue means "go idle".
    let next = x86_64::instructions::interrupts::without_interrupts(|| {
        let mut queue = TASK_READY_QUEUE.lock();
        let next = if queue.is_empty() {
            idle
        } else {
            queue.remove(0).0
        };
        if cur != idle {
            queue.push(TaskPtr(cur));
        }
        next
    });

    // Idle with nothing runnable: no switch needed.
    if next == cur {
        return;
    }

    // SAFETY: `cur` is alive (queued unless it is idle); `next` was taken out
    // of the queue and is this task's until it yields again.
    unsafe { switch_context(&mut (*cur).context, &(*next).context) };
}

/// Block the current task for `ticks` timer ticks.
pub fn delay(ticks: u64) {
    if ticks == 0 {
        return;
    }

    let cur = current_task();
    let idle = IDLE_TASK.load(Ordering::Relaxed);
    assert!(!idle.is_null(), "delay called before init_idle");
    assert!(cur != idle, "the idle task cannot delay");

    // Queue and pick the next task atomically: a tick landing between the two
    // steps would wake `cur` back into the ready queue while it still runs.
    let next = x86_64::instructions::interrupts::without_interrupts(|| {
        unsafe { (*cur).ticks_to_delay = ticks };
        TASK_DELAYED_QUEUE.lock().push(TaskPtr(cur));

        let mut queue = TASK_READY_QUEUE.lock();
        if queue.is_empty() {
            idle
        } else {
            queue.remove(0).0
        }
    });

    // SAFETY: `cur` is alive in the delayed queue; `next` came out of the
    // ready queue (or is idle) and owns the CPU until it yields.
    unsafe { switch_context(&mut (*cur).context, &(*next).context) };
}

/// Block the current task until someone calls `unpark` on it.
#[allow(dead_code)]
pub fn park() {
    let cur = current_task();
    let idle = IDLE_TASK.load(Ordering::Relaxed);
    assert!(!idle.is_null(), "park called before init_idle");
    assert!(cur != idle, "the idle task cannot park");

    let next = x86_64::instructions::interrupts::without_interrupts(|| {
        TASK_PARKED_QUEUE.lock().push(TaskPtr(cur));

        let mut queue = TASK_READY_QUEUE.lock();
        if queue.is_empty() {
            idle
        } else {
            queue.remove(0).0
        }
    });

    // SAFETY: `cur` is alive in the parked queue; `next` came out of the ready
    // queue (or is idle) and owns the CPU until it yields.
    unsafe { switch_context(&mut (*cur).context, &(*next).context) };
}

/// Wake a parked task; a no-op if it is not currently parked.
#[allow(dead_code)]
pub fn unpark(task: *mut Task) {
    x86_64::instructions::interrupts::without_interrupts(|| {
        let mut parked = TASK_PARKED_QUEUE.lock();
        if let Some(pos) = parked.iter().position(|t| t.0 == task) {
            let task = parked.swap_remove(pos);
            TASK_READY_QUEUE.lock().push(task);
        }
    });
}

/// Terminate the current task with `status`, then schedule another task. Never
/// returns: the exited task stays out of the ready queue and is reclaimed
/// later by `reclaim_all_exited_tasks`.
pub fn exit(status: u8) -> ! {
    let cur = current_task();
    let idle = IDLE_TASK.load(Ordering::Relaxed);
    assert!(!idle.is_null(), "exit called before init_idle");
    assert!(cur != idle, "the idle task cannot exit");

    let next = x86_64::instructions::interrupts::without_interrupts(|| {
        unsafe { (*cur).exit_status = status };
        TASK_EXITED_QUEUE.lock().push(TaskPtr(cur));

        let mut queue = TASK_READY_QUEUE.lock();
        if queue.is_empty() {
            idle
        } else {
            queue.remove(0).0
        }
    });

    // SAFETY: `cur` is alive in the exited queue; `next` came out of the ready
    // queue (or is idle) and owns the CPU until it yields.
    unsafe { switch_context(&mut (*cur).context, &(*next).context) };
    unreachable!("an exited task was resumed");
}

/// Drop every task in the exited queue, freeing its kernel stack.
pub fn reclaim_all_exited_tasks() {
    loop {
        let task = x86_64::instructions::interrupts::without_interrupts(|| {
            let mut queue = TASK_EXITED_QUEUE.lock();
            if queue.is_empty() {
                None
            } else {
                Some(queue.remove(0).0)
            }
        });

        let Some(task) = task else { break };
        // Move the TCB onto our stack before dropping: `Drop` frees the pages
        // it currently lives on, and the drop glue must not touch them after.
        // SAFETY: exited tasks are never scheduled again, so nobody else reads
        // this TCB.
        let task = unsafe { core::ptr::read(task) };
        println!("task: reclaimed task {:?} with status {}", task, task.exit_status);
        drop(task);
    }
}

/// Age the delayed queue by one tick, moving expired tasks to the ready queue.
/// Called from the timer interrupt.
pub fn on_timer_tick() {
    let mut delayed = TASK_DELAYED_QUEUE.lock();
    let mut ready = TASK_READY_QUEUE.lock();

    let mut i = 0;
    while i < delayed.len() {
        let task = delayed[i].0;
        let left = unsafe { (*task).ticks_to_delay };
        if left <= 1 {
            ready.push(delayed.swap_remove(i));
        } else {
            unsafe { (*task).ticks_to_delay = left - 1 };
            i += 1;
        }
    }
}

/// Start task scheduler. Never returns.
pub fn start_scheduler() -> ! {
    let idle = IDLE_TASK.load(Ordering::Relaxed);
    assert!(!idle.is_null(), "start_scheduler called before init_idle");

    let next = {
        let mut queue = TASK_READY_QUEUE.lock();
        if queue.is_empty() {
            idle
        } else {
            queue.remove(0).0
        }
    };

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
