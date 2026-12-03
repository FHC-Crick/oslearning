// src/main.rs
#![no_std]
#![no_main]

use log::info;

use crate::dev::display::vga;

mod dev;
mod print;
mod logger;

core::arch::global_asm!(include_str!("asm/startup.asm"));

#[unsafe(no_mangle)]
pub extern "C" fn start_rust_kernel(_mbi_magic: u32, _mbi_base: u64) {
    vga::init();
    logger::init();
    main();
}


pub extern "C" fn main() {
    println!("Hello world is back!");
    info!("Some info");
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}
