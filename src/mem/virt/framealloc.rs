use alloc::vec::Vec;

use x86_64::VirtAddr;
use x86_64::structures::paging::PageTableFlags;

use crate::mem::bitmap::Bitmap;
use crate::mem::virt::{VMALLOC_ZONE_END, VMALLOC_ZONE_START, paging};
use crate::mem::PAGE_SIZE_4KIB;

pub struct VirtFrameAllocator {
    /// Address of the first page in the pool.
    start: VirtAddr,
    /// One bit per pool page. An allocation of `n` usable pages sets `n + 1`
    /// bits: the guard page plus the pages the caller gets.
    frames: Bitmap,
    /// Every allocation as `(guard page, total reserved pages)`. A fault on a
    /// guard page is a bug in the caller, not a lazy-mapping request.
    guards: Vec<(usize, usize)>,
}

impl VirtFrameAllocator {
    pub fn new(start: VirtAddr, end: VirtAddr) -> Self {
        let total = ((end.as_u64() - start.as_u64()) / PAGE_SIZE_4KIB) as usize;
        Self {
            start,
            frames: Bitmap::new(total),
            guards: Vec::new(),
        }
    }

    /// Reserves `n` pages and returns the address of the first usable one. The
    /// page right before it is a guard page. Nothing is mapped here.
    pub fn alloc(&mut self, n: usize) -> Option<VirtAddr> {
        if n == 0 {
            return None;
        }
        let total = n.checked_add(1)?;
        let len = self.frames.len();
        if total > len {
            return None;
        }

        let first = (0..=len - total)
            .find(|&i| (i..i + total).all(|idx| self.frames.get_bit(idx) == Some(false)))?;
        self.frames.set_range(first, total)?;
        self.guards.push((first, total));

        Some(self.start + ((first + 1) * PAGE_SIZE_4KIB as usize) as u64)
    }

    /// Releases a range previously returned by [`Self::alloc`]. The guard page
    /// must still be reserved and `n` must match the allocation.
    pub fn free(&mut self, va: VirtAddr, n: usize) -> Option<()> {
        if n == 0 || va.as_u64() % PAGE_SIZE_4KIB != 0 {
            return None;
        }
        let first = (va.as_u64().checked_sub(self.start.as_u64())? / PAGE_SIZE_4KIB) as usize;
        let first = first.checked_sub(1)?;
        let total = n.checked_add(1)?;

        let pos = self
            .guards
            .iter()
            .position(|&(start, len)| start == first && len == total)?;
        self.frames.clear_range(first, total)?;
        self.guards.swap_remove(pos);
        Some(())
    }
}

pub static VIRT_FRAME_ALLOCATOR: spin::Mutex<Option<VirtFrameAllocator>> = spin::Mutex::new(None);

pub fn init() {
    *VIRT_FRAME_ALLOCATOR.lock() = Some(VirtFrameAllocator::new(VMALLOC_ZONE_START, VMALLOC_ZONE_END));
}

/// Reserves `n` virtual pages in the vmalloc pool. No physical frame is
/// touched until the memory is first accessed.
pub fn alloc_frames(n: usize) -> Option<VirtAddr> {
    VIRT_FRAME_ALLOCATOR.lock().as_mut()?.alloc(n)
}

/// Releases a range reserved by [`alloc_frames`], unmapping the pages that were
/// faulted in and returning their frames to the physical allocator. Pages never
/// touched have nothing to undo.
pub fn free_frames(va: VirtAddr, n: usize) -> Option<()> {
    VIRT_FRAME_ALLOCATOR.lock().as_mut()?.free(va, n)?;

    for i in 0..n {
        let page_va = va + (i * PAGE_SIZE_4KIB as usize) as u64;
        if paging::is_mapped(page_va) {
            let frame = paging::unmap(page_va);
            crate::mem::phys::framealloc::dealloc_frames(frame, 1)
                .expect("failed to return a vmalloc frame");
        }
    }
    Some(())
}

/// Services a not-present fault on an allocated pool page by mapping a fresh
/// zeroed frame into it. Panics on guard pages and unallocated addresses.
pub fn handle_fault(va: VirtAddr) {
    let va = va.align_down(PAGE_SIZE_4KIB);
    let idx = ((va.as_u64() - VMALLOC_ZONE_START.as_u64()) / PAGE_SIZE_4KIB) as usize;

    {
        let mut lock = VIRT_FRAME_ALLOCATOR.lock();
        let fa = lock.as_mut().expect("vmalloc fault before allocator init");
        let is_guard = fa.guards.iter().any(|&(first, _)| first == idx);
        assert!(
            fa.frames.get_bit(idx) == Some(true) && !is_guard,
            "vmalloc fault at {va:?}: guard or unallocated page"
        );
    }

    let frame = crate::mem::phys::framealloc::alloc_frames_raw(1)
        .expect("out of physical memory on page fault")
        .start;
    // No NO_EXECUTE: the boot path never enabled EFER.NXE.
    unsafe { paging::map(va, frame.start_address(), PageTableFlags::PRESENT | PageTableFlags::WRITABLE) };
}
