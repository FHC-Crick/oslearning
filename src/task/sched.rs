use core::{
    ptr::null_mut,
    sync::atomic::{AtomicPtr, Ordering},
};

use alloc::vec::Vec;

use crate::{
    println,
    task::{STACK_CANARY_MAGIC, Task, context::TaskContext, idle::IDLE_TASK},
};

/// Raw task pointers in the ready queue. `*mut Task` is `!Send`, but the queue
/// is only touched on a single core, never concurrently from two CPU threads.
#[repr(transparent)]
pub struct TaskPtr(pub *mut Task);
unsafe impl Send for TaskPtr {}

pub(super) static TASK_READY_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());
static TASK_DELAYED_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());
static TASK_PARKED_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());
static TASK_EXITED_QUEUE: spin::Mutex<Vec<TaskPtr>> = spin::Mutex::new(Vec::new());

/// TCB of the task currently owning the CPU. `switch_context` updates it as
/// the stack is swapped, so it always matches the running stack.
static CURRENT_TASK: AtomicPtr<Task> = AtomicPtr::new(null_mut());

pub fn current_task() -> *mut Task {
    CURRENT_TASK.load(Ordering::Relaxed)
}

/// Panic if the task's stack overflowed into its TCB and clobbered the canary.
fn assert_stack_intact(task: *mut Task) {
    assert!(
        unsafe { (*task).stack_canary } == STACK_CANARY_MAGIC,
        "kernel stack overflow: TCB canary corrupted"
    );
}

/// Yield task and put it to ready queue. When nothing else is runnable, hand
/// the CPU to the idle task instead.
pub fn yield_now() {
    let cur = current_task();
    assert_stack_intact(cur);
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
    unsafe { switch_context(&mut (*cur).context, &(*next).context, next) };
}

/// Block the current task for `ticks` timer ticks.
pub fn delay(ticks: u64) {
    if ticks == 0 {
        return;
    }

    let cur = current_task();
    assert_stack_intact(cur);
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
    unsafe { switch_context(&mut (*cur).context, &(*next).context, next) };
}

/// Block the current task until someone calls `unpark` on it.
#[allow(dead_code)]
pub fn park() {
    let cur = current_task();
    assert_stack_intact(cur);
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
    unsafe { switch_context(&mut (*cur).context, &(*next).context, next) };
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
#[allow(dead_code)]
pub fn exit(status: u8) -> ! {
    let cur = current_task();
    assert_stack_intact(cur);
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
    unsafe { switch_context(&mut (*cur).context, &(*next).context, next) };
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
    unsafe { switch_context(&mut boot_context, &(*next).context, next) };

    unreachable!("scheduler: resumed the boot context");
}

/// First code a fresh task runs: `TaskContext::new` puts this address where
/// `switch_context` returns to, with this task already in `CURRENT_TASK`.
pub(crate) extern "C" fn task_entry_trampoline() -> ! {
    // SAFETY: switch_context stored this task's TCB before resuming its stack;
    // only one task runs on a single core.
    let task = unsafe { &*current_task() };
    (task.entry)(task.args.clone())
}

/// Save rflags and the callee-saved registers into `_old`, load them from
/// `_new`, swap stacks and `ret` into the new task's return address. RFLAGS
/// matters because tasks are switched from an IRQ handler (IF clear); without
/// restoring it the resumed task would run with interrupts off.
#[unsafe(naked)]
extern "C" fn switch_context(_old: *mut TaskContext, _new: *const TaskContext, _next: *mut Task) {
    core::arch::naked_asm!(
        // rdi = old, rsi = new, rdx = next task. Field offsets come from the
        // #[repr(C)] TaskContext layout.
        "pushfq",
        // Keep interrupts off until the new context's popfq, so no tick can
        // observe the new rsp paired with the old CURRENT_TASK.
        "cli",
        "pop rax",
        "mov [rdi + {rflags_off}], rax",
        "mov [rdi + {r15_off}], r15",
        "mov [rdi + {r14_off}], r14",
        "mov [rdi + {r13_off}], r13",
        "mov [rdi + {r12_off}], r12",
        "mov [rdi + {rbp_off}], rbp",
        "mov [rdi + {rbx_off}], rbx",
        "mov [rdi + {rsp_off}], rsp",
        // Resume the new task; its rsp points at the return address `ret`
        // consumes.
        "mov r15, [rsi + {r15_off}]",
        "mov r14, [rsi + {r14_off}]",
        "mov r13, [rsi + {r13_off}]",
        "mov r12, [rsi + {r12_off}]",
        "mov rbp, [rsi + {rbp_off}]",
        "mov rbx, [rsi + {rbx_off}]",
        "mov rsp, [rsi + {rsp_off}]",
        "mov [rip + {current}], rdx",
        "push qword ptr [rsi + {rflags_off}]",
        "popfq",
        "ret",
        r15_off = const core::mem::offset_of!(TaskContext, r15),
        r14_off = const core::mem::offset_of!(TaskContext, r14),
        r13_off = const core::mem::offset_of!(TaskContext, r13),
        r12_off = const core::mem::offset_of!(TaskContext, r12),
        rbp_off = const core::mem::offset_of!(TaskContext, rbp),
        rbx_off = const core::mem::offset_of!(TaskContext, rbx),
        rflags_off = const core::mem::offset_of!(TaskContext, rflags),
        rsp_off = const core::mem::offset_of!(TaskContext, rsp),
        current = sym CURRENT_TASK,
    );
}
