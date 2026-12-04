use x86_64::structures::idt::InterruptStackFrame;

use crate::println;

pub extern "x86-interrupt" fn on_breakpoint(frame: InterruptStackFrame) {
    println!("breakpoint");
    println!("frame: {frame:#?}");
}