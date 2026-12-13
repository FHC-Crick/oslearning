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

/// Spare pages so the usable base can be aligned up to `TASK_STACK_SIZE`.
const TASK_STACK_SLACK_FRAMES: usize = 3;

/// Must be a power of two: `current_task` recovers the stack base from `rsp`
/// by masking these bits off.
pub const TASK_STACK_SIZE: usize = TASK_STACK_FRAMES * crate::mem::PAGE_SIZE_4KIB as usize;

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
    /// Base of the whole frame reservation, kept so `Drop` can release it.
    /// The TCB itself sits at the *aligned* stack base, not here.
    kernel_stack: VirtAddr,
    entry: TaskEntry,
    args: TaskArgs,
    context: TaskContext,
    /// Ticks left before the task leaves the delayed queue; 0 when not timed.
    ticks_to_delay: u64,
    /// Status passed to `exit`; 0 until the task exits.
    exit_status: u8,
}

impl core::fmt::Debug for Task {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Task: entry {:?}, args {:?}", self.entry, self.args)
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        framealloc::dealloc_frames(self.kernel_stack, TASK_STACK_FRAMES + TASK_STACK_SLACK_FRAMES)
            .expect("task: failed to free its kernel stack");
    }
}

impl Task {
    /// Allocate an aligned kernel stack and place the TCB at its base.
    pub fn new(entry: TaskEntry, args: &[&str]) -> *mut Task {
        assert!(TASK_STACK_SIZE.is_power_of_two());
        assert!(core::mem::size_of::<Task>() <= TASK_STACK_SIZE);

        // The frame allocator is only page aligned, so reserve spare pages and
        // align the usable base up to a full stack size.
        let raw = framealloc::alloc_frames(TASK_STACK_FRAMES + TASK_STACK_SLACK_FRAMES)
            .expect("task: out of virtual frames for a kernel stack");
        let base = VirtAddr::new(
            (raw.as_u64() + (TASK_STACK_SIZE as u64 - 1)) & !(TASK_STACK_SIZE as u64 - 1),
        );
        let stack_top = base + TASK_STACK_SIZE as u64;

        // Pre-fault every stack page. If a task's stack touches a lazy page
        // while the CPU is pushing an interrupt frame, that push faults again
        // and double faults before the page-fault handler can ever run.
        unsafe { core::ptr::write_bytes(base.as_mut_ptr::<u8>(), 0, TASK_STACK_SIZE) };

        let task = Task {
            kernel_stack: raw,
            entry,
            args: TaskArgs::new(args),
            context: TaskContext::new(stack_top, sched::task_entry_trampoline),
            ticks_to_delay: 0,
            exit_status: 0,
        };
        let tcb = base.as_mut_ptr::<Task>();
        unsafe { tcb.write(task) };
        tcb
    }
}

pub fn spawn(entry: TaskEntry, args: &[&str]) {
    TASK_READY_QUEUE.lock().push(sched::TaskPtr(Task::new(entry, args)));
}
