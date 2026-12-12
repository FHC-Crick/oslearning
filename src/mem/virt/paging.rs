use x86_64::{
    PhysAddr, VirtAddr,
    registers::control::Cr3,
    structures::paging::{
        FrameAllocator, Mapper, OffsetPageTable, Page, PageTable, PageTableFlags, PhysFrame,
        Size4KiB, Translate,
    },
};

use crate::mem::{DIRECT_MAP_BASE, phys_to_virt};

/// Hands out zeroed physical frames for page-table levels the mapper creates.
struct GlobalFrameAllocator;

unsafe impl FrameAllocator<Size4KiB> for GlobalFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame<Size4KiB>> {
        crate::mem::phys::framealloc::alloc_frames_raw(1).map(|range| range.start)
    }
}

/// Return current active table.
fn root_page_table() -> &'static mut PageTable {
    let (frame, _) = Cr3::read();
    unsafe { frame_to_page_table(frame) }
}

/// Convert the content in a 4kiB page to a page table.
///
/// # Safety
/// `pf` should contain a valid page table.
unsafe fn frame_to_page_table(pf: PhysFrame) -> &'static mut PageTable {
    unsafe { &mut *(phys_to_virt(pf.start_address()).as_mut_ptr()) }
}

/// The boot direct map reaches every page table, so no recursive mapping is
/// needed to walk them.
fn mapper() -> OffsetPageTable<'static> {
    unsafe { OffsetPageTable::new(root_page_table(), VirtAddr::new(DIRECT_MAP_BASE)) }
}

/// Maps `va` to `pa` with `flags`. Panics if `va` is already mapped.
///
/// # Safety
/// `pa` must not be mapped anywhere else with conflicting flags.
pub unsafe fn map(va: VirtAddr, pa: PhysAddr, flags: PageTableFlags) {
    let mut alloc = GlobalFrameAllocator;
    unsafe {
        mapper()
            .map_to(
                Page::<Size4KiB>::containing_address(va),
                PhysFrame::<Size4KiB>::containing_address(pa),
                flags,
                &mut alloc,
            )
            .expect("failed to map page")
            .flush()
    }
}

/// Whether `va` currently has a mapping.
pub fn is_mapped(va: VirtAddr) -> bool {
    mapper().translate_addr(va).is_some()
}

/// Removes the mapping for `va` and returns the physical frame behind it.
pub fn unmap(va: VirtAddr) -> PhysFrame {
    let (frame, flush) = mapper()
        .unmap(Page::<Size4KiB>::containing_address(va))
        .expect("failed to unmap page");
    flush.flush();
    frame
}
