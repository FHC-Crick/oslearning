use x86_64::VirtAddr;

use crate::{BOOT_INFO_PHYS, bootinfo::MemoryRegionIterator, println};

/// Physical base of the direct map (`HIGH_BASE` in linker.ld).
pub const DIRECT_MAP_BASE: u64 = 0xFFFF_8000_0000_0000;

pub fn init() {
    parse_mem_info();
}

fn parse_mem_info() {
    // OK to unwrap here -- `BOOT_INFO_PHYS` initialized during startup.
    let bootinfo_base = DIRECT_MAP_BASE + BOOT_INFO_PHYS.get().unwrap().as_u64();
    let first_mmap = VirtAddr::new(bootinfo_base + 4);

    for tag in MemoryRegionIterator::new(first_mmap) {
        println!("{:?}", tag);
    }
}
