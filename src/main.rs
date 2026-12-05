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

    // Try to trigger a kernel stack overflow by a lot of recursion.
    // fn recursive_sum(n: usize) -> usize {
    //     if n == 0 {
    //         0
    //     } else {
    //         n + recursive_sum(n - 1)
    //     }
    // }
    // println!("{}", recursive_sum(10000));
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}
