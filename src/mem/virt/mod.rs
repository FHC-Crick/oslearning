use x86_64::VirtAddr;

pub mod framealloc;
pub mod paging;

/// 4 GiB of lazily backed vmalloc space (PML4 entry 480, unused by the boot
/// direct map and kernel stack).
pub const VMALLOC_ZONE_START: VirtAddr = VirtAddr::new(0xFFFF_F000_0000_0000);
pub const VMALLOC_ZONE_END: VirtAddr = VirtAddr::new(0xFFFF_F001_0000_0000);

pub fn init() {
    framealloc::init();

    // Bookkeeping self-check: one page gets a guard at the pool base, and a
    // zero-length request is rejected.
    let first = framealloc::alloc_frames(1).expect("vmalloc self-check failed");
    assert_eq!(first, VMALLOC_ZONE_START + crate::mem::PAGE_SIZE_4KIB);
    assert!(framealloc::alloc_frames(0).is_none());
}
