use core::ops::Index;

use x86_64::VirtAddr;

use crate::mem::virt::framealloc;
use crate::task::{context::TaskContext, sched::TASK_READY_QUEUE};

pub mod context;
pub mod sched;
pub mod idle;

pub static TASK_ARGS_MAX_LEN: usize = 32;
pub static TASK_ARGS_MAX_CNT: usize = 8;

pub const TASK_STACK_FRAMES: usize = 4;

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

#[derive(Debug)]
#[repr(C)]
pub struct Task {
    /// Base of the whole frame reservation, kept so the allocation is owned by
    /// the task. The TCB itself sits at the *aligned* stack base, not here.
    #[allow(dead_code)]
    kernel_stack: VirtAddr,
    entry: TaskEntry,
    args: TaskArgs,
    context: TaskContext,
    /// Ticks left before the task leaves the delayed queue; 0 when not timed.
    ticks_to_delay: u64,
}

impl Task {
    /// Allocate an aligned kernel stack and place the TCB at its base.
    pub fn new(entry: TaskEntry, args: &[&str]) -> *mut Task {
        assert!(TASK_STACK_SIZE.is_power_of_two());
        assert!(core::mem::size_of::<Task>() <= TASK_STACK_SIZE);

        // The frame allocator is only page aligned, so reserve 3 spare pages
        // and align the usable base up to a full stack size.
        let raw = framealloc::alloc_frames(TASK_STACK_FRAMES + 3)
            .expect("task: out of virtual frames for a kernel stack");
        let base = VirtAddr::new(
            (raw.as_u64() + (TASK_STACK_SIZE as u64 - 1)) & !(TASK_STACK_SIZE as u64 - 1),
        );
        let stack_top = base + TASK_STACK_SIZE as u64;

        let task = Task {
            kernel_stack: raw,
            entry,
            args: TaskArgs::new(args),
            context: TaskContext::new(stack_top, sched::task_entry_trampoline),
            ticks_to_delay: 0,
        };
        let tcb = base.as_mut_ptr::<Task>();
        unsafe { tcb.write(task) };
        tcb
    }
}

pub fn spawn(entry: TaskEntry, args: &[&str]) {
    TASK_READY_QUEUE.lock().push(sched::TaskPtr(Task::new(entry, args)));
}
