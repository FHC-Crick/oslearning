use core::ops::Deref;

use x86_64::structures::paging::frame::PhysFrameRange;
use x86_64::{PhysAddr, structures::paging::PhysFrame};

use crate::mem::bitmap::StaticBitmap;

pub struct PhysFrameAllocator {
    /// Physical address of the first allocatable frame.
    start: PhysAddr,
    /// One bit per allocatable frame; the bitmap's own frames sit before `start`.
    frames: StaticBitmap,
}

use crate::mem::{PAGE_SIZE_4KIB, phys_to_virt};

impl PhysFrameAllocator {
    /// # Safety
    /// `start..end` must be RAM not used by anything else; the allocator
    /// claims its leading frames for the bitmap and hands out the rest.
    pub unsafe fn new(start: PhysAddr, end: PhysAddr) -> Self {
        let total = ((end - start) / PAGE_SIZE_4KIB) as usize;
        let bitmap_bytes = total.div_ceil(8);
        let bitmap_frames = bitmap_bytes.div_ceil(PAGE_SIZE_4KIB as usize);

        // Physical memory is reached through the direct map.
        let bitmap_ptr = phys_to_virt(start);
        unsafe { core::ptr::write_bytes(bitmap_ptr.as_u64() as *mut u8, 0, bitmap_bytes) };

        Self {
            start: start + (bitmap_frames * PAGE_SIZE_4KIB as usize) as u64,
            frames: unsafe {
                StaticBitmap::from_raw(
                    core::slice::from_raw_parts_mut(bitmap_ptr.as_u64() as *mut u8, bitmap_bytes),
                    total - bitmap_frames,
                )
            },
        }
    }
}

use crate::mem::{USABLE_PHYS_MEM_END, USABLE_PHYS_MEM_START};
use crate::println;

pub static PHYS_FRAME_ALLOCATOR: spin::Mutex<Option<PhysFrameAllocator>> = spin::Mutex::new(None);

pub fn init() {
    let start = USABLE_PHYS_MEM_START
        .get()
        .unwrap()
        .align_up(PAGE_SIZE_4KIB);
    let end = USABLE_PHYS_MEM_END
        .get()
        .unwrap()
        .align_down(PAGE_SIZE_4KIB);

    *PHYS_FRAME_ALLOCATOR.lock() = Some(unsafe { PhysFrameAllocator::new(start, end) });
}

/// Allocates `n` contiguous fresh (zeroed) frames that are never freed. Used
/// for frames the kernel keeps forever, such as page tables.
pub fn alloc_frames_raw(n: usize) -> Option<PhysFrameRange> {
    PHYS_FRAME_ALLOCATOR.lock().as_mut().and_then(|fa| {
        let len = fa.frames.len();
        if n == 0 || n > len {
            return None;
        }

        let first =
            (0..=len - n).find(|&i| (i..i + n).all(|idx| fa.frames.get_bit(idx) == Some(false)))?;
        fa.frames.set_range(first, n)?;

        let addr = fa.start + (first * PAGE_SIZE_4KIB as usize) as u64;
        // The frames are handed out through the direct map, so zero them here.
        unsafe {
            core::ptr::write_bytes(
                phys_to_virt(addr).as_u64() as *mut u8,
                0,
                n * PAGE_SIZE_4KIB as usize,
            )
        };
        let start = PhysFrame::containing_address(addr);
        Some(PhysFrame::range(start, start + n as u64))
    })
}

/// Allocates `n` contiguous fresh (zeroed) frames. The frames are returned on
/// drop of the wrapper; use `Deref` to reach the underlying range.
pub fn alloc_frames(n: usize) -> Option<RaiiPhysFrameRange> {
    alloc_frames_raw(n).map(|inner| RaiiPhysFrameRange { inner })
}

/// Frees `n` frames starting at `first`. Fails for a frame outside the managed
/// range or one that is already free.
pub fn dealloc_frames(first: PhysFrame, n: usize) -> Option<()> {
    PHYS_FRAME_ALLOCATOR.lock().as_mut().and_then(|fa| {
        let first_addr = first.start_address();
        if n == 0 || first_addr < fa.start {
            return None;
        }
        let len = fa.frames.len();
        let idx = ((first_addr - fa.start) / PAGE_SIZE_4KIB) as usize;
        if idx > len || n > len - idx {
            return None;
        }
        // Allocated frames have their bit set, so a clear bit means a double free.
        if (idx..idx + n).any(|i| fa.frames.get_bit(i) != Some(true)) {
            return None;
        }
        fa.frames.clear_range(idx, n)?;
        Some(())
    })
}

/// RAII wrapper for a range of allocated frames: freed when dropped.
#[derive(Debug)]
pub struct RaiiPhysFrameRange {
    inner: PhysFrameRange,
}

impl Deref for RaiiPhysFrameRange {
    type Target = PhysFrameRange;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl Drop for RaiiPhysFrameRange {
    fn drop(&mut self) {
        println!("Dropping {:?}", self.inner);
        dealloc_frames(self.inner.start, self.inner.len() as usize);
    }
}
