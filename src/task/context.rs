use x86_64::VirtAddr;

/// Callee-saved state of a task, filled by `switch_context`.
///
/// A task is only switched out inside the `switch_context` call, so every
/// caller-saved register is already dead there; saving the callee-saved set
/// plus the return address (both live on the task's stack) is enough.
#[repr(C)]
#[derive(Debug)]
pub struct TaskContext {
    /// Stack pointer pointing at the saved callee-saved registers; the return
    /// address sits right above them.
    rsp: u64,
}

impl TaskContext {
    /// Placeholder used for the throw-away context that starts the scheduler.
    pub fn empty() -> Self {
        Self { rsp: 0 }
    }

    /// Build a context that starts executing `entry` on the stack ending at
    /// `stack_top`.
    pub fn new(stack_top: VirtAddr, entry: extern "C" fn() -> !) -> Self {
        // switch_context pops six callee-saved registers before `ret`, so the
        // entry address sits right below the top and rsp starts under it at
        // stack_top - 56, which makes rsp = stack_top - 8 after `ret` (the
        // SysV state of a just-called function).
        const SAVED_REGS: u64 = 6; // must match the pop list in switch_context
        let return_slot = stack_top - 8;
        unsafe { return_slot.as_mut_ptr::<u64>().write(entry as usize as u64) };
        let rsp = stack_top - 8 - SAVED_REGS * 8;
        Self { rsp: rsp.as_u64() }
    }
}
