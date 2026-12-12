use x86_64::{PhysAddr, VirtAddr};

use crate::{
    BOOT_INFO_PHYS,
    bootinfo::{MemoryRegion, MemoryRegionIterator, MemoryRegionType},
    println,
};

pub mod bitmap;
pub mod phys;
pub mod virt;

/// Physical base of the direct map (`HIGH_BASE` in linker.ld).
pub const DIRECT_MAP_BASE: u64 = 0xFFFF_8000_0000_0000;

pub const PAGE_SIZE_4KIB: u64 = 4096;

pub static USABLE_PHYS_MEM_START: spin::Once<PhysAddr> = spin::Once::new();
pub static USABLE_PHYS_MEM_END: spin::Once<PhysAddr> = spin::Once::new();

pub fn phys_to_virt(pa: PhysAddr) -> VirtAddr {
    VirtAddr::new(pa.as_u64() + DIRECT_MAP_BASE)
}

pub fn init() {
    parse_mem_info();
    phys::framealloc::init();
    phys::heap::init();
    virt::init();
}

fn parse_mem_info() {
    // OK to unwrap here -- `BOOT_INFO_PHYS` initialized during startup.
    let bootinfo_base = DIRECT_MAP_BASE + BOOT_INFO_PHYS.get().unwrap().as_u64();
    let first_mmap = VirtAddr::new(bootinfo_base + 4);

    unsafe extern "C" {
        fn kernel_end();
    }

    println!("kernel_end: {:#x}", kernel_end as *const () as usize);

    let mut kernel_at: Option<MemoryRegion> = None;
    let kernel_end_phys = kernel_end as *const () as u64 - DIRECT_MAP_BASE;

    for tag in MemoryRegionIterator::new(first_mmap) {
        if tag.start() <= kernel_end_phys && kernel_end_phys < tag.start() + tag.size() {
            kernel_at = Some(tag);
            break;
        }
    }

    println!("kernel_at {:?}", kernel_at);
    assert_eq!(kernel_at.unwrap().typ(), MemoryRegionType::Usable);
    let usable_phys_mem_end = kernel_at.unwrap().start() + kernel_at.unwrap().size();

    USABLE_PHYS_MEM_START.call_once(|| PhysAddr::new(kernel_end_phys));
    USABLE_PHYS_MEM_END.call_once(|| PhysAddr::new(usable_phys_mem_end));

    println!(
        "Usable physical memory [{:?}, {:?})",
        USABLE_PHYS_MEM_START.get().unwrap(),
        USABLE_PHYS_MEM_END.get().unwrap()
    );
}
