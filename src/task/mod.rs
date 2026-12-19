use core::ops::Index;

use x86_64::VirtAddr;

use crate::mem::virt::framealloc;
use crate::task::{context::TaskContext, sched::TASK_READY_QUEUE};

pub mod context;
pub mod sched;
pub mod idle;

pub const TASK_ARGS_MAX_LEN: usize = 32;
pub const TASK_ARGS_MAX_CNT: usize = 8;

pub const TASK_STACK_FRAMES: usize = 4;

pub const TASK_STACK_SIZE: usize = TASK_STACK_FRAMES * crate::mem::PAGE_SIZE_4KIB as usize;

/// For stack overflow canary test. The value is `"canary\0\0"` read as 
/// a little-endian u64.
pub const STACK_CANARY_MAGIC: u64 = 0x0000_7972_616e_6163;

pub type TaskEntry = fn(args: TaskArgs) -> !;

#[derive(Debug, Clone)]
pub struct TaskArgs {
    args: heapless::Vec<heapless::String<TASK_ARGS_MAX_LEN>, TASK_ARGS_MAX_CNT>,
}

impl TaskArgs {
    pub fn new(args: &[&str]) -> Self {
        let mut ret = Self {
            args: heapless::Vec::new(),
        };
        for arg in args.iter() {
            let mut s = heapless::String::new();
            s.push_str(*arg).expect("task: argument too long");
            ret.args.push(s).expect("task: too many arguments");
        }
        ret
    }
}

impl Index<usize> for TaskArgs {
    type Output = heapless::String<TASK_ARGS_MAX_LEN>;

    fn index(&self, index: usize) -> &Self::Output {
        &self.args[index]
    }
}

#[repr(C)]
pub struct Task {
    /// Base of the kernel stack reservation, where the TCB lives; kept so
    /// `Drop` can release it.
    kernel_stack: VirtAddr,
    entry: TaskEntry,
    args: TaskArgs,
    context: TaskContext,
    /// Ticks left before the task leaves the delayed queue; 0 when not timed.
    ticks_to_delay: u64,
    /// Status passed to `exit`; 0 until the task exits.
    exit_status: u8,
    /// Last on purpose: the stack grows down into the TCB from here, so an
    /// overflow clobbers this before any other field.
    stack_canary: u64,
}

impl core::fmt::Debug for Task {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Task: entry {:?}, args {:?}", self.entry, self.args)
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        framealloc::dealloc_frames(self.kernel_stack, TASK_STACK_FRAMES)
            .expect("task: failed to free its kernel stack");
    }
}

impl Task {
    /// Allocate a kernel stack and place the TCB at its base.
    pub fn new(entry: TaskEntry, args: &[&str]) -> *mut Task {
        assert!(core::mem::size_of::<Task>() <= TASK_STACK_SIZE);

        let base = framealloc::alloc_frames(TASK_STACK_FRAMES)
            .expect("task: out of virtual frames for a kernel stack");
        let stack_top = base + TASK_STACK_SIZE as u64;

        // Pre-fault every stack page. If a task's stack touches a lazy page
        // while the CPU is pushing an interrupt frame, that push faults again
        // and double faults before the page-fault handler can ever run.
        unsafe { core::ptr::write_bytes(base.as_mut_ptr::<u8>(), 0, TASK_STACK_SIZE) };

        let task = Task {
            kernel_stack: base,
            entry,
            args: TaskArgs::new(args),
            context: TaskContext::new(stack_top, sched::task_entry_trampoline),
            ticks_to_delay: 0,
            exit_status: 0,
            stack_canary: STACK_CANARY_MAGIC,
        };
        let tcb = base.as_mut_ptr::<Task>();
        unsafe { tcb.write(task) };
        tcb
    }
}

pub fn spawn(entry: TaskEntry, args: &[&str]) {
    // Build the task before touching the queue: allocating and zeroing the
    // stack is slow, and a timer tick must never spin on TASK_READY_QUEUE.
    let task = Task::new(entry, args);
    x86_64::instructions::interrupts::without_interrupts(|| {
        TASK_READY_QUEUE.lock().push(sched::TaskPtr(task));
    });
}
