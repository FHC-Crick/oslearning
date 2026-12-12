use x86_64::registers::control::Cr2;
use x86_64::structures::idt::{InterruptStackFrame, PageFaultErrorCode};

use crate::mem::virt::{VMALLOC_ZONE_END, VMALLOC_ZONE_START, framealloc};
use crate::println;

pub extern "x86-interrupt" fn on_breakpoint(frame: InterruptStackFrame) {
    println!("breakpoint");
    println!("frame: {frame:#?}");
}

pub extern "x86-interrupt" fn on_page_fault(frame: InterruptStackFrame, err: PageFaultErrorCode) {
    let va = Cr2::read().expect("page fault with a non-canonical address");
    if va < VMALLOC_ZONE_START
        || va >= VMALLOC_ZONE_END
        || err.contains(PageFaultErrorCode::PROTECTION_VIOLATION)
    {
        panic!("unhandled page fault at {va:?} ({err:?})\nframe: {frame:#?}");
    }
    framealloc::handle_fault(va);
}

pub extern "x86-interrupt" fn on_double_fault(frame: InterruptStackFrame, _err: u64) -> ! {
    println!("double fault");
    println!("frame: {frame:#?}");
    panic!("double fault occurred, giving up.");
}
