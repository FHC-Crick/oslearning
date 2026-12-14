use x86_64::VirtAddr;

/// Callee-saved state of a task, filled by `switch_context`.
///
/// A task is only switched out inside the `switch_context` call, so every
/// caller-saved register is already dead there; saving the callee-saved set
/// plus RFLAGS is enough. `rsp` is the task's stack pointer at that call: it
/// points at the return address that the resume path does a `ret` through.
#[repr(C)]
#[derive(Debug)]
pub struct TaskContext {
    pub(super) r15: u64,
    pub(super) r14: u64,
    pub(super) r13: u64,
    pub(super) r12: u64,
    pub(super) rbp: u64,
    pub(super) rbx: u64,
    /// RFLAGS captured at switch time. Restoring it re-enables interrupts for
    /// tasks switched out from an IRQ handler.
    pub(super) rflags: u64,
    pub(super) rsp: u64,
}

impl TaskContext {
    /// Placeholder used for the throw-away context that starts the scheduler.
    pub fn empty() -> Self {
        Self {
            r15: 0,
            r14: 0,
            r13: 0,
            r12: 0,
            rbp: 0,
            rbx: 0,
            rflags: 0,
            rsp: 0,
        }
    }

    /// Build a context that starts executing `entry` on the stack ending at
    /// `stack_top`.
    pub fn new(stack_top: VirtAddr, entry: extern "C" fn() -> !) -> Self {
        // The fabricated stack holds only the return address; `ret` consumes
        // it and lands in `entry`.
        let return_slot = stack_top - 8;
        unsafe { return_slot.as_mut_ptr::<u64>().write(entry as usize as u64) };

        Self {
            r15: 0,
            r14: 0,
            r13: 0,
            r12: 0,
            rbp: 0,
            rbx: 0,
            // IF=1 plus the always-set bit 1: the first task starts with
            // interrupts on, which is what delivers the pending timer tick.
            rflags: 0x202,
            rsp: return_slot.as_u64(),
        }
    }
}
