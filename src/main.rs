#![no_std]
#![no_main]

use crate::dev::display::vga;

mod dev;
mod print;

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[unsafe(no_mangle)]
pub extern "C" fn main() {
    vga::init();
    println!("Hello world is back!");
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}
