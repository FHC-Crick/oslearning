// src/main.rs
#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use crate::dev::display::vga;

mod dev;
mod print;
mod traps;

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[unsafe(no_mangle)]
pub extern "C" fn start_rust_kernel(_mbi_magic: u32, _mbi_base: u64) {
    vga::init();
    main();
}

pub extern "C" fn main() {
    println!("Hello world is back!");
    
    traps::init();

    unsafe { core::arch::asm!("int3"); }
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}
