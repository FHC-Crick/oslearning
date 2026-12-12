use x86_64::VirtAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MemoryRegionType {
    Usable = 1,
    Reserved,
    AcpiReclaimable,
    AcpiReserved,
    BadMap,
    #[allow(dead_code)]
    Unknown(u32),
    EndOfMap = 0xFFFF_FFFF,
}

impl MemoryRegionType {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => MemoryRegionType::Usable,
            2 => MemoryRegionType::Reserved,
            3 => MemoryRegionType::AcpiReclaimable,
            4 => MemoryRegionType::AcpiReserved,
            5 => MemoryRegionType::BadMap,
            0xFFFF_FFFF => MemoryRegionType::EndOfMap,
            _ => MemoryRegionType::Unknown(v),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryRegion {
    start: u64,
    size: u64,
    typ: MemoryRegionType,
}

impl core::fmt::Debug for MemoryRegion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "MemoryRegion [{:#x}, {:#x}), type {:?}",
            self.start,
            self.start + self.size,
            self.typ
        )
    }
}

impl MemoryRegion {
    /// SAFETY: The `base` address should actually points to valid memory information.
    pub unsafe fn from_raw_unchecked(base: VirtAddr) -> Self {
        let ptr = base.as_u64() as *const u64;
        unsafe {
            Self {
                start: core::ptr::read_unaligned(ptr),
                size: core::ptr::read_unaligned(ptr.add(1)),
                typ: MemoryRegionType::from_u32(
                    core::ptr::read_unaligned(ptr.add(2) as *const u32),
                ),
            }
        }
    }

    pub fn from_raw(base: VirtAddr) -> Option<Self> {
        let ret = unsafe { MemoryRegion::from_raw_unchecked(base) };
        match ret.typ {
            MemoryRegionType::Unknown(_) => None,
            _ => Some(ret),
        }
    }

    pub fn start(&self) -> u64 {
        self.start
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn typ(&self) -> MemoryRegionType {
        self.typ
    }
}

pub struct MemoryRegionIterator {
    current: VirtAddr,
}

impl MemoryRegionIterator {
    pub fn new(base: VirtAddr) -> Self {
        Self { current: base }
    }
}

impl Iterator for MemoryRegionIterator {
    type Item = MemoryRegion;

    fn next(&mut self) -> Option<Self::Item> {
        let current_tag = MemoryRegion::from_raw(self.current);
        match current_tag {
            Some(tag) => {
                self.current += core::mem::size_of::<MemoryRegion>() as u64;
                if tag.typ == MemoryRegionType::EndOfMap {
                    None
                } else {
                    Some(tag)
                }
            }
            None => None,
        }
    }
}
