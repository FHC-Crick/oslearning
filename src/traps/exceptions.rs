use x86_64::structures::idt::InterruptStackFrame;

use crate::println;

pub extern "x86-interrupt" fn on_breakpoint(frame: InterruptStackFrame) {
    println!("breakpoint");
    println!("frame: {frame:#?}");
}

pub extern "x86-interrupt" fn on_double_fault(frame: InterruptStackFrame, _err_code: u64) -> ! {
    println!("double fault");
    println!("frame: {frame:#?}");
    panic!("double fault occurred, giving up.");
}
